use sqlx::PgPool;
use uuid::Uuid;

use crate::server::AppError;

/// Per-board membership role ordered by privilege (`Viewer < Member < Owner`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Role {
    Viewer,
    Member,
    Owner,
}

impl Role {
    /// Returns the lowercase database/API string representation of this role.
    pub const fn as_str(self) -> &'static str {
        match self {
            Self::Viewer => "viewer",
            Self::Member => "member",
            Self::Owner => "owner",
        }
    }

    /// Parses a lowercase role string (`"viewer"`, `"member"`, `"owner"`).
    pub fn parse(raw: &str) -> Option<Self> {
        match raw {
            "viewer" => Some(Self::Viewer),
            "member" => Some(Self::Member),
            "owner" => Some(Self::Owner),
            _ => None,
        }
    }

    fn from_db(raw: &str) -> Result<Self, AppError> {
        Self::parse(raw).ok_or_else(|| {
            AppError::Internal(format!("unexpected board_members.role value: {raw}"))
        })
    }
}

/// Every board-scoped authorization action defined in `PRD.md` (F3) and `API.md` (§3, §5).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum BoardAction {
    GetBoard,
    UpdateBoard,
    DeleteBoard,
    AddMember,
    SetMemberRole,
    RemoveMember,
    LeaveBoard,
    CreateList,
    RenameList,
    MoveList,
    DeleteList,
    CreateCard,
    GetCard,
    UpdateCard,
    MoveCard,
    AssignCard,
    DeleteCard,
    CreateComment,
    DeleteComment { is_author: bool },
}

/// Evaluates whether `actual` board role satisfies the minimum required `min` role.
///
/// Non-members (`None`) receive `AppError::NotFound` so board existence is never leaked.
pub fn check_role(actual: Option<Role>, min: Role) -> Result<Role, AppError> {
    match actual {
        None => Err(AppError::NotFound),
        Some(role) if role >= min => Ok(role),
        Some(_) => Err(AppError::Forbidden),
    }
}

/// Pure board-action authorization check enforcing the `PRD.md` F3 and `API.md` §5 matrix.
///
/// Keeps every board permission rule in one place, including non-monotonic actions:
/// `LeaveBoard` forbids `Owner`, and `DeleteComment` allows `Owner` on any comment,
/// `Member` on their own comment only, and rejects `Viewer`.
pub fn check_action(actual: Option<Role>, action: BoardAction) -> Result<Role, AppError> {
    match action {
        BoardAction::GetBoard | BoardAction::GetCard => check_role(actual, Role::Viewer),
        BoardAction::CreateList
        | BoardAction::RenameList
        | BoardAction::MoveList
        | BoardAction::CreateCard
        | BoardAction::UpdateCard
        | BoardAction::MoveCard
        | BoardAction::AssignCard
        | BoardAction::DeleteCard
        | BoardAction::CreateComment => check_role(actual, Role::Member),
        BoardAction::UpdateBoard
        | BoardAction::DeleteBoard
        | BoardAction::AddMember
        | BoardAction::SetMemberRole
        | BoardAction::RemoveMember
        | BoardAction::DeleteList => check_role(actual, Role::Owner),
        BoardAction::DeleteComment { is_author } => {
            let role = check_role(actual, Role::Member)?;
            if role == Role::Owner || is_author {
                Ok(role)
            } else {
                Err(AppError::Forbidden)
            }
        }
        BoardAction::LeaveBoard => {
            let role = check_role(actual, Role::Viewer)?;
            if role == Role::Owner {
                // Each board always has a single owner; owners must delete the board instead.
                Err(AppError::Forbidden)
            } else {
                Ok(role)
            }
        }
    }
}

/// Returns whether a user with `actual` board role can be assigned to a card (`Owner` or `Member`).
pub fn can_be_card_assignee(actual: Option<Role>) -> bool {
    matches!(actual, Some(role) if role >= Role::Member)
}

/// Returns whether `role` can be assigned when adding or updating a non-owner member.
pub fn can_grant_member_role(role: Role) -> bool {
    role < Role::Owner
}

/// Returns whether an existing member with `target_role` can have their role changed or be removed.
pub fn can_manage_member(target_role: Role) -> bool {
    target_role < Role::Owner
}

async fn load_member_role(
    pool: &PgPool,
    user_id: Uuid,
    board_id: Uuid,
) -> Result<Option<Role>, AppError> {
    let raw_role = sqlx::query_scalar!(
        r#"
        SELECT role
        FROM board_members
        WHERE board_id = $1 AND user_id = $2
        "#,
        board_id,
        user_id,
    )
    .fetch_optional(pool)
    .await?;

    raw_role.as_deref().map(Role::from_db).transpose()
}

/// Verifies that `user_id` belongs to `board_id` with at least `min` role.
///
/// Returns `AppError::NotFound` if `user_id` is not a member (or `board_id` does not exist),
/// and `AppError::Forbidden` if the member's role is lower than `min`.
pub async fn require_role(
    pool: &PgPool,
    user_id: Uuid,
    board_id: Uuid,
    min: Role,
) -> Result<Role, AppError> {
    let actual = load_member_role(pool, user_id, board_id).await?;
    check_role(actual, min)
}

/// Verifies that `user_id` is allowed to perform `action` on `board_id`.
pub async fn require_action(
    pool: &PgPool,
    user_id: Uuid,
    board_id: Uuid,
    action: BoardAction,
) -> Result<Role, AppError> {
    let actual = load_member_role(pool, user_id, board_id).await?;
    check_action(actual, action)
}

#[cfg(test)]
mod tests {
    use super::*;

    const ALL_ACTORS: [Option<Role>; 4] = [
        None,
        Some(Role::Viewer),
        Some(Role::Member),
        Some(Role::Owner),
    ];

    const ALL_BOARD_ACTIONS: [BoardAction; 20] = [
        BoardAction::GetBoard,
        BoardAction::UpdateBoard,
        BoardAction::DeleteBoard,
        BoardAction::AddMember,
        BoardAction::SetMemberRole,
        BoardAction::RemoveMember,
        BoardAction::LeaveBoard,
        BoardAction::CreateList,
        BoardAction::RenameList,
        BoardAction::MoveList,
        BoardAction::DeleteList,
        BoardAction::CreateCard,
        BoardAction::GetCard,
        BoardAction::UpdateCard,
        BoardAction::MoveCard,
        BoardAction::AssignCard,
        BoardAction::DeleteCard,
        BoardAction::CreateComment,
        BoardAction::DeleteComment { is_author: true },
        BoardAction::DeleteComment { is_author: false },
    ];

    fn expected_for_actor(
        actor: Option<Role>,
        viewer_ok: bool,
        member_ok: bool,
        owner_ok: bool,
    ) -> Result<Role, AppError> {
        let Some(role) = actor else {
            return Err(AppError::NotFound);
        };
        let allowed = match role {
            Role::Viewer => viewer_ok,
            Role::Member => member_ok,
            Role::Owner => owner_ok,
        };
        if allowed {
            Ok(role)
        } else {
            Err(AppError::Forbidden)
        }
    }

    #[test]
    fn role_ordering_is_viewer_lt_member_lt_owner() {
        assert!(Role::Viewer < Role::Member);
        assert!(Role::Member < Role::Owner);
        assert!(Role::Viewer < Role::Owner);

        let mut roles = [Role::Owner, Role::Viewer, Role::Member];
        roles.sort();
        assert_eq!(roles, [Role::Viewer, Role::Member, Role::Owner]);
    }

    #[test]
    fn role_string_conversion_is_strict_and_roundtrips() {
        for role in [Role::Viewer, Role::Member, Role::Owner] {
            let s = role.as_str();
            assert_eq!(Role::parse(s), Some(role));
            assert_eq!(Role::from_db(s), Ok(role));
        }

        for invalid in ["", "admin", "OWNER", "Member", " viewer", "guest"] {
            assert_eq!(Role::parse(invalid), None);
            assert!(matches!(Role::from_db(invalid), Err(AppError::Internal(_))));
        }
    }

    #[test]
    fn check_role_covers_all_actor_and_minimum_combinations() {
        let cases = [
            // Non-member always receives NotFound regardless of minimum role.
            (None, Role::Viewer, Err(AppError::NotFound)),
            (None, Role::Member, Err(AppError::NotFound)),
            (None, Role::Owner, Err(AppError::NotFound)),
            // Viewer can only satisfy Viewer.
            (Some(Role::Viewer), Role::Viewer, Ok(Role::Viewer)),
            (Some(Role::Viewer), Role::Member, Err(AppError::Forbidden)),
            (Some(Role::Viewer), Role::Owner, Err(AppError::Forbidden)),
            // Member satisfies Viewer and Member.
            (Some(Role::Member), Role::Viewer, Ok(Role::Member)),
            (Some(Role::Member), Role::Member, Ok(Role::Member)),
            (Some(Role::Member), Role::Owner, Err(AppError::Forbidden)),
            // Owner satisfies every threshold.
            (Some(Role::Owner), Role::Viewer, Ok(Role::Owner)),
            (Some(Role::Owner), Role::Member, Ok(Role::Owner)),
            (Some(Role::Owner), Role::Owner, Ok(Role::Owner)),
        ];

        for (actual, min, expected) in cases {
            assert_eq!(
                check_role(actual, min),
                expected,
                "check_role({actual:?}, {min:?})"
            );
        }
    }

    #[test]
    fn prd_f3_role_action_matrix_is_enforced_exhaustively() {
        // Every row from PRD.md §2 F3 ("Anggota & Role (per-board)"):
        // (label, actions, owner_ok, member_ok, viewer_ok)
        let prd_rows: [(&str, &[BoardAction], bool, bool, bool); 11] = [
            (
                "Melihat board, list, card, komentar",
                &[BoardAction::GetBoard, BoardAction::GetCard],
                true,
                true,
                true,
            ),
            (
                "Ubah nama/deskripsi board, hapus board",
                &[BoardAction::UpdateBoard, BoardAction::DeleteBoard],
                true,
                false,
                false,
            ),
            (
                "Kelola anggota (tambah, ubah role, keluarkan)",
                &[
                    BoardAction::AddMember,
                    BoardAction::SetMemberRole,
                    BoardAction::RemoveMember,
                ],
                true,
                false,
                false,
            ),
            (
                "Buat, ganti nama, urutkan list",
                &[
                    BoardAction::CreateList,
                    BoardAction::RenameList,
                    BoardAction::MoveList,
                ],
                true,
                true,
                false,
            ),
            ("Hapus list", &[BoardAction::DeleteList], true, false, false),
            (
                "Buat, edit, pindah, hapus card",
                &[
                    BoardAction::CreateCard,
                    BoardAction::UpdateCard,
                    BoardAction::MoveCard,
                    BoardAction::DeleteCard,
                ],
                true,
                true,
                false,
            ),
            (
                "Menugaskan (assign) card",
                &[BoardAction::AssignCard],
                true,
                true,
                false,
            ),
            (
                "Menulis komentar",
                &[BoardAction::CreateComment],
                true,
                true,
                false,
            ),
            (
                "Hapus komentar milik sendiri",
                &[BoardAction::DeleteComment { is_author: true }],
                true,
                true,
                false,
            ),
            (
                "Hapus komentar milik anggota lain",
                &[BoardAction::DeleteComment { is_author: false }],
                true,
                false,
                false,
            ),
            (
                "Keluar dari board",
                &[BoardAction::LeaveBoard],
                false,
                true,
                true,
            ),
        ];

        for (row_name, actions, owner_ok, member_ok, viewer_ok) in prd_rows {
            for &action in actions {
                for actor in ALL_ACTORS {
                    let expected = expected_for_actor(actor, viewer_ok, member_ok, owner_ok);
                    assert_eq!(
                        check_action(actor, action),
                        expected,
                        "PRD row '{row_name}' failed for actor={actor:?}, action={action:?}"
                    );
                }
            }
        }
    }

    #[test]
    fn api_section_5_summary_matrix_matches_every_board_endpoint() {
        // Exhaustively verify every BoardAction variant so new variants cannot go untested.
        let endpoint_matrix: Vec<(&str, BoardAction, bool, bool, bool)> = ALL_BOARD_ACTIONS
            .into_iter()
            .map(|action| match action {
                BoardAction::GetBoard => ("boards/get", action, true, true, true),
                BoardAction::GetCard => ("cards/get", action, true, true, true),
                BoardAction::CreateList => ("lists/create", action, false, true, true),
                BoardAction::RenameList => ("lists/rename", action, false, true, true),
                BoardAction::MoveList => ("lists/move", action, false, true, true),
                BoardAction::CreateCard => ("cards/create", action, false, true, true),
                BoardAction::UpdateCard => ("cards/update", action, false, true, true),
                BoardAction::MoveCard => ("cards/move", action, false, true, true),
                BoardAction::AssignCard => ("cards/assign", action, false, true, true),
                BoardAction::DeleteCard => ("cards/delete", action, false, true, true),
                BoardAction::CreateComment => ("comments/create", action, false, true, true),
                BoardAction::DeleteComment { is_author: true } => {
                    ("comments/delete (milik sendiri)", action, false, true, true)
                }
                BoardAction::DeleteComment { is_author: false } => {
                    ("comments/delete (semua)", action, false, false, true)
                }
                // API.md §3.3 & PRD.md F3: Member and Viewer can leave; Owner gets Forbidden.
                BoardAction::LeaveBoard => ("members/leave", action, true, true, false),
                BoardAction::UpdateBoard => ("boards/update", action, false, false, true),
                BoardAction::DeleteBoard => ("boards/delete", action, false, false, true),
                BoardAction::AddMember => ("members/add", action, false, false, true),
                BoardAction::SetMemberRole => ("members/set_role", action, false, false, true),
                BoardAction::RemoveMember => ("members/remove", action, false, false, true),
                BoardAction::DeleteList => ("lists/delete", action, false, false, true),
            })
            .collect();

        assert_eq!(endpoint_matrix.len(), ALL_BOARD_ACTIONS.len());

        for (endpoint, action, viewer_ok, member_ok, owner_ok) in endpoint_matrix {
            for actor in ALL_ACTORS {
                let expected = expected_for_actor(actor, viewer_ok, member_ok, owner_ok);
                assert_eq!(
                    check_action(actor, action),
                    expected,
                    "API.md §5 '{endpoint}' failed for actor={actor:?}"
                );
            }
        }
    }

    #[test]
    fn target_role_and_assignee_rules_enforce_owner_and_viewer_boundaries() {
        assert!(!can_be_card_assignee(None));
        assert!(!can_be_card_assignee(Some(Role::Viewer)));
        assert!(can_be_card_assignee(Some(Role::Member)));
        assert!(can_be_card_assignee(Some(Role::Owner)));

        assert!(can_grant_member_role(Role::Viewer));
        assert!(can_grant_member_role(Role::Member));
        assert!(!can_grant_member_role(Role::Owner));

        assert!(can_manage_member(Role::Viewer));
        assert!(can_manage_member(Role::Member));
        assert!(!can_manage_member(Role::Owner));
    }
}
