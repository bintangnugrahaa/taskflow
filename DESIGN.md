# DESIGN.md — Aturan Visual UI

> Tujuan: hasil UI seragam. **Hanya pakai token di dokumen ini.** Dilarang nilai arbitrer Tailwind (`w-[372px]`, `text-[#123456]`, `p-[13px]`) dan dilarang warna/font di luar daftar. Butuh token baru? Tambahkan di sini dan di `style/tailwind.css` dulu. Terakhir diperbarui: 2026-12-05.

## 1. Prinsip

- Bersih, terang, banyak ruang kosong. Tidak ada dekorasi berlebihan.
- Satu warna aksen (biru). Warna lain hanya untuk status.
- Teks UI dalam **Bahasa Indonesia**, nada singkat dan ramah ("Simpan", "Batal", "Tambah card").
- Tailwind **4**, class utility langsung di `view!`. Tidak ada CSS kustom selain `style/tailwind.css`.
- Tanpa dark mode, tanpa library UI/ikon eksternal. Ikon = SVG inline sederhana (stroke 1.5, 20×20).

## 2. Token — `style/tailwind.css`

```css
@import "tailwindcss";
@source "../src/**/*.rs";

@font-face {
  font-family: "Inter";
  font-style: normal;
  font-weight: 100 900;
  font-display: swap;
  src: url("/fonts/InterVariable.woff2") format("woff2");
}

@theme {
  /* Font */
  --font-sans: "Inter", ui-sans-serif, system-ui, -apple-system, "Segoe UI", Roboto, sans-serif;

  /* Primary (biru) */
  --color-primary-50:  #eff6ff;
  --color-primary-100: #dbeafe;
  --color-primary-500: #3b82f6;
  --color-primary-600: #2563eb;
  --color-primary-700: #1d4ed8;

  /* Netral: pakai skala slate bawaan Tailwind (slate-50 … slate-900) */

  /* Status */
  --color-success-100: #dcfce7;  --color-success-600: #16a34a;  --color-success-700: #15803d;
  --color-warning-100: #fef3c7;  --color-warning-600: #d97706;
  --color-danger-100:  #fee2e2;  --color-danger-600:  #dc2626;  --color-danger-700:  #b91c1c;
}

body { @apply bg-slate-100 text-slate-900 font-sans antialiased; }
```

Font **Inter** (variable) di-host sendiri: `public/fonts/InterVariable.woff2` dengan `@font-face` di `tailwind.css`, `font-display: swap`. Jangan memuat dari CDN.

## 3. Warna & Pemakaian

| Peran | Class | Dipakai untuk |
|-------|-------|---------------|
| Latar halaman | `bg-slate-100` | `<body>`, area board |
| Permukaan | `bg-white` | card, modal, navbar, dropdown |
| Kolom list | `bg-slate-200` | latar kolom list |
| Teks utama | `text-slate-900` | judul, isi |
| Teks sekunder | `text-slate-600` | deskripsi, label |
| Teks pudar | `text-slate-500` | placeholder, waktu |
| Garis/border | `border-slate-200` (di atas putih) / `border-slate-300` (input) | |
| Aksi utama | `bg-primary-600` hover `bg-primary-700`, teks `text-white` | tombol utama |
| Tautan teks | `text-primary-600` hover `text-primary-700` | tautan navigasi inline |
| Fokus | `ring-2 ring-primary-500` | semua elemen interaktif |
| Sukses | `bg-success-100 text-success-700` | badge Member, toast sukses |
| Peringatan | `bg-warning-100 text-warning-600` | badge belum dibaca bila perlu |
| Bahaya | `bg-danger-600 hover:bg-danger-700 text-white` / `text-danger-600` / `bg-danger-100 text-danger-700` | hapus, error, banner alert form |

Badge role:

| Role | Class |
|------|-------|
| Owner | `bg-primary-100 text-primary-700` |
| Member | `bg-success-100 text-success-700` |
| Viewer | `bg-slate-200 text-slate-600` |

Rasio kontras: teks harus minimal AA. Jangan menaruh `text-slate-500` di atas `bg-slate-200` untuk teks penting.

## 4. Tipografi

| Peran | Class |
|-------|-------|
| Judul halaman | `text-2xl font-semibold text-slate-900` |
| Judul bagian / modal | `text-lg font-semibold` |
| Judul list | `text-sm font-semibold text-slate-700` |
| Judul card | `text-sm font-medium text-slate-900` |
| Teks isi | `text-sm text-slate-700` |
| Teks kecil / meta | `text-xs text-slate-500` |
| Label form | `text-sm font-medium text-slate-700` |

Hanya `font-normal`, `font-medium`, `font-semibold`. Jangan `font-bold`. Tinggi baris default Tailwind.

## 5. Spacing, Radius, Bayangan

Hanya skala Tailwind default, dan hanya nilai berikut:

| Kegunaan | Nilai |
|----------|-------|
| Jarak kecil (ikon–teks, badge, header form) | `gap-1`, `gap-2`, `space-y-1`, `mb-1` |
| Padding dalam card/list item | `p-3` |
| Padding dalam input/banner alert | `px-3 py-2` |
| Padding modal/panel | `p-6` |
| Jarak antar elemen form | `space-y-4` |
| Jarak antar card dalam list | `space-y-2` |
| Jarak antar list | `gap-4` |
| Padding halaman | `px-4 py-6` (mobile), `px-6 py-8` (≥ `md`) |
| Radius kontrol (tombol, input) | `rounded-md` |
| Radius card & list | `rounded-lg` |
| Radius modal | `rounded-xl` |
| Radius badge/avatar | `rounded-full` |
| Bayangan card | `shadow-xs` |
| Bayangan dropdown/modal | `shadow-lg` |

Utilitas tata letak standar (`min-h-screen`, `w-full`, `text-center`, `max-w-sm` / `max-w-*`, serta utilitas `flex`/`grid`) boleh dipakai sesuai kebutuhan layout tanpa nilai arbitrer (`[...]`).

## 6. Layout

- **Navbar:** `h-14 bg-white border-b border-slate-200 px-4 flex items-center justify-between`. Kiri: logo "TaskFlow" (`text-lg font-semibold text-primary-600`). Kanan: lonceng notifikasi, nama pengguna, tombol "Keluar".
- **Halaman daftar board (`/boards`):** kontainer `max-w-5xl mx-auto`, grid `grid gap-4 sm:grid-cols-2 lg:grid-cols-3`.
- **Halaman board (`/boards/:id`):** header board (nama, badge role, tombol "Anggota"), lalu area kolom `flex gap-4 overflow-x-auto items-start pb-4`.
- **Kolom list:** `w-72 shrink-0 bg-slate-200 rounded-lg p-3`; di dalamnya `space-y-2`. Maks tinggi isi `max-h-[...]` **dilarang**; gunakan `overflow-y-auto` pada wadah card dengan tinggi mengikuti flex.
- **Form auth:** kartu `max-w-sm mx-auto mt-16 bg-white rounded-xl shadow-lg p-6 space-y-4`.

## 7. Komponen (resep class)

Semua resep disalin apa adanya. Komponen Leptos di `src/components/` membungkus resep ini supaya tidak diulang.

**Tombol utama**
`inline-flex items-center justify-center gap-2 rounded-md bg-primary-600 px-4 py-2 text-sm font-medium text-white hover:bg-primary-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed`

**Tombol sekunder**
`... rounded-md bg-white px-4 py-2 text-sm font-medium text-slate-700 border border-slate-300 hover:bg-slate-50 ...` (fokus/disabled sama)

**Tombol bahaya**
`... rounded-md bg-danger-600 px-4 py-2 text-sm font-medium text-white hover:bg-danger-700 ...`

**Tombol teks/ikon**
`rounded-md p-2 text-slate-500 hover:bg-slate-100 hover:text-slate-700 focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden disabled:opacity-50 disabled:cursor-not-allowed`

**Tautan teks**
`font-medium text-primary-600 hover:text-primary-700 rounded-md focus-visible:ring-2 focus-visible:ring-primary-500 focus-visible:outline-hidden`

**Banner error form**
`rounded-md bg-danger-100 px-3 py-2 text-sm text-danger-700` (pakai `role="alert"`).

**Input / textarea / select**
`block w-full rounded-md border border-slate-300 bg-white px-3 py-2 text-sm text-slate-900 placeholder:text-slate-500 focus:border-primary-500 focus:ring-2 focus:ring-primary-500 focus:outline-hidden`
Status error: tambahkan `border-danger-600`, pesan di bawahnya `mt-1 text-xs text-danger-600`.

**Card (item tugas)**
`rounded-lg bg-white p-3 shadow-xs border border-slate-200 hover:border-slate-300 cursor-pointer`
Saat diseret: `opacity-50`. Area tujuan drop: `ring-2 ring-primary-500`.
Isi: judul (`text-sm font-medium`), baris meta (`mt-2 flex items-center gap-2 text-xs text-slate-500`) berisi jumlah komentar dan avatar assignee.

**Avatar assignee**
`inline-flex h-6 w-6 items-center justify-center rounded-full bg-primary-100 text-xs font-medium text-primary-700` berisi inisial (1–2 huruf, kapital).

**Badge**
`inline-flex items-center rounded-full px-2 py-0.5 text-xs font-medium` + warna sesuai tabel role.

**Modal**
Latar: `fixed inset-0 z-40 bg-slate-900/50 flex items-start justify-center overflow-y-auto p-4`. Panel: `w-full max-w-2xl mt-16 rounded-xl bg-white p-6 shadow-lg`. Tutup dengan tombol ✕ dan klik latar. Modal anggota memakai `max-w-lg`.

**Dropdown notifikasi**
`absolute right-0 mt-2 w-80 max-h-96 overflow-y-auto rounded-lg bg-white shadow-lg border border-slate-200 z-50`. Item: `px-4 py-3 text-sm hover:bg-slate-50`; belum dibaca: `bg-primary-50`. Badge lonceng: `absolute -top-1 -right-1 min-w-5 h-5 rounded-full bg-danger-600 px-1 text-xs font-medium text-white flex items-center justify-center`.

**Toast**
Wadah kanan atas: `fixed top-4 right-4 z-50 space-y-2 max-w-sm`. Item toast: `rounded-lg bg-white shadow-lg border border-slate-200 border-l-4 px-4 py-3 text-sm text-slate-900 flex items-start justify-between gap-2`, dengan aksen kiri sukses `border-l-success-600` atau error `border-l-danger-600` dan tombol tutup `✕` (`Tombol teks/ikon`). Hilang otomatis 4 detik. Notifikasi real-time baru juga tampil sebagai toast.

**State kosong**
`rounded-lg border border-dashed border-slate-300 bg-white p-8 text-center text-sm text-slate-500` dengan satu kalimat ajakan + satu tombol utama.

**Loading**
Teks "Memuat…" `text-sm text-slate-500`, atau kerangka `animate-pulse rounded-lg bg-slate-200 h-20`. Tanpa spinner kustom.

## 8. Perilaku UI Wajib

- Elemen interaktif punya state `hover`, `focus-visible`, dan `disabled`. Jangan hapus outline fokus tanpa pengganti `ring`.
- Aksi destruktif (hapus board/list/card/komentar, keluarkan anggota) meminta konfirmasi sederhana (`window.confirm` cukup untuk MVP; jangan membuat modal konfirmasi khusus).
- Tombol submit dinonaktifkan dan menampilkan "Menyimpan…" selama server function berjalan; untuk tombol aksi non-simpan gunakan label progres yang sesuai (mis. "Keluar…" pada tombol "Keluar").
- Kontrol yang tidak boleh dipakai role saat ini (mis. Viewer) **disembunyikan**, bukan hanya dinonaktifkan. Server tetap memeriksa izin.
- Pesan error dari server ditampilkan lewat toast (tanpa kode `KODE:`); pada form autentikasi (`/login`, `/register`), error server juga boleh ditampilkan sebagai banner `role="alert"` di dalam form. Error validasi field selalu tampil di bawah field.
- Format waktu: relatif singkat untuk notifikasi/komentar ("2 menit lalu"), tanggal penuh `3 Des 2026` untuk selebihnya.

## 9. Responsif

- Breakpoint standar Tailwind: `sm`, `md`, `lg`. Rancang untuk desktop dulu; mobile cukup tidak rusak (area board bisa digeser horizontal, modal memenuhi lebar).
- Drag-and-drop hanya untuk mouse. Di perangkat sentuh, card dapat dibuka dan diedit tetapi tidak dipindah (di luar cakupan MVP).

## 10. Aksesibilitas Dasar

- Gunakan elemen semantik (`<button>`, `<nav>`, `<main>`, `<label for>`); jangan `<div>` yang diberi `on:click`.
- Ikon tanpa teks wajib `aria-label`. Modal: `role="dialog"` + `aria-modal="true"`, tutup dengan tombol `Esc`.
- Semua `<input>` punya `<label>`.
