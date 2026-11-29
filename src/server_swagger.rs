use warp::{Filter, Reply};

const VERSION: &str = include_str!(concat!(env!("OUT_DIR"), "/version.txt"));

/// Serve the OpenAPI spec at /api-docs/openapi.yaml
pub fn openapi_spec() -> impl Filter<Extract = impl Reply, Error = warp::Rejection> + Clone {
    warp::path!("api-docs" / "openapi.yaml")
        .and(warp::get())
        .map(|| {
            let spec = include_str!("../openapi.yaml").to_owned();
            warp::reply::with_header(spec, "Content-Type", "application/x-yaml")
        })
}

/// Serve the vendored Swagger UI stylesheet
pub fn swagger_css() -> impl Filter<Extract = impl Reply, Error = warp::Rejection> + Clone {
    warp::path!("api-docs" / "swagger-ui.css")
        .and(warp::get())
        .map(|| {
            let css = include_str!("../swagger-ui.css").to_owned();
            warp::reply::with_header(
                warp::reply::with_header(css, "Content-Type", "text/css"),
                "Cache-Control",
                "public, max-age=31536000, immutable",
            )
        })
}

/// Serve the vendored Swagger UI bundle script
pub fn swagger_bundle_js() -> impl Filter<Extract = impl Reply, Error = warp::Rejection> + Clone {
    warp::path!("api-docs" / "swagger-ui-bundle.js")
        .and(warp::get())
        .map(|| {
            let js = include_str!("../swagger-ui-bundle.js").to_owned();
            warp::reply::with_header(
                warp::reply::with_header(js, "Content-Type", "application/javascript"),
                "Cache-Control",
                "public, max-age=31536000, immutable",
            )
        })
}

/// Serve the API documentation page at /api-docs: Swagger UI set into the
/// station page's fascia, so the product has one surface, not two.
pub fn swagger_ui() -> impl Filter<Extract = impl Reply, Error = warp::Rejection> + Clone {
    warp::path!("api-docs").and(warp::get()).map(|| {
        let html =
            include_str!("../templates/api-docs.html").replace("{{ version }}", VERSION.trim());
        warp::reply::html(html)
    })
}
