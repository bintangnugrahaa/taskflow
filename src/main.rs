#[cfg(feature = "ssr")]
#[tokio::main]
async fn main() {
    use std::sync::Arc;

    use axum::{Router, routing::post};
    use leptos::prelude::*;
    use leptos_axum::{LeptosRoutes, generate_route_list};
    use sqlx::postgres::PgPoolOptions;
    use taskflow::{
        app::{App, shell},
        server::{Config, Hub},
    };

    dotenvy::dotenv().ok();

    let config = Config::from_env();
    let pool = PgPoolOptions::new()
        .max_connections(5)
        .connect(&config.database_url)
        .await
        .expect("failed to connect to PostgreSQL");
    let hub = Arc::new(Hub);

    let conf = get_configuration(None).expect("failed to load Leptos configuration");
    let addr = conf.leptos_options.site_addr;
    let leptos_options = conf.leptos_options;
    let routes = generate_route_list(App);

    let provide_ctx = {
        let pool = pool.clone();
        let hub = hub.clone();
        let config = config.clone();
        move || {
            provide_context(pool.clone());
            provide_context(hub.clone());
            provide_context(config.clone());
        }
    };

    let app = Router::new()
        .route(
            "/api/{*fn_name}",
            post({
                let provide_ctx = provide_ctx.clone();
                move |req| leptos_axum::handle_server_fns_with_context(provide_ctx.clone(), req)
            }),
        )
        .leptos_routes_with_context(&leptos_options, routes, provide_ctx.clone(), {
            let leptos_options = leptos_options.clone();
            move || shell(leptos_options.clone())
        })
        .fallback(leptos_axum::file_and_error_handler_with_context(
            provide_ctx,
            shell,
        ))
        .with_state(leptos_options);

    let listener = tokio::net::TcpListener::bind(&addr)
        .await
        .expect("failed to bind TCP listener");
    axum::serve(listener, app.into_make_service())
        .await
        .expect("server exited with error");
}

#[cfg(not(feature = "ssr"))]
fn main() {}
