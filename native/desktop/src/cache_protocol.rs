use base64::{engine::general_purpose::URL_SAFE_NO_PAD, Engine};
use dioxus_desktop::wry::{
    http::{Request, Response, StatusCode},
    WebViewId,
};
use std::{
    borrow::Cow,
    fs,
    path::{Path, PathBuf},
};

pub(crate) const SCHEME: &str = "wallpaper-cache";

#[cfg(target_os = "windows")]
pub(crate) fn image_url(path: &str) -> String {
    format!(
        "http://{SCHEME}.localhost/{}",
        URL_SAFE_NO_PAD.encode(path.as_bytes())
    )
}

#[cfg(not(target_os = "windows"))]
pub(crate) fn image_url(path: &str) -> String {
    format!(
        "{SCHEME}://localhost/{}",
        URL_SAFE_NO_PAD.encode(path.as_bytes())
    )
}

pub(crate) fn handler(
    _webview: WebViewId,
    request: Request<Vec<u8>>,
) -> Response<Cow<'static, [u8]>> {
    let cache_root = match hub::services::app_cache_dir() {
        Ok(root) => root,
        Err(error) => return error_response(StatusCode::INTERNAL_SERVER_ERROR, error.to_string()),
    };
    let encoded = request.uri().path().trim_start_matches('/');
    let path = match resolve_path(encoded, &cache_root) {
        Ok(path) => path,
        Err(error) => return error_response(error.status, error.message),
    };
    let bytes = match fs::read(&path) {
        Ok(bytes) => bytes,
        Err(error) => {
            return error_response(
                StatusCode::INTERNAL_SERVER_ERROR,
                format!("Failed to read cached image: {error}"),
            );
        }
    };
    Response::builder()
        .status(StatusCode::OK)
        .header("content-type", content_type(&path))
        .header("access-control-allow-origin", "*")
        .header("cache-control", "private, max-age=3600")
        .body(Cow::Owned(bytes))
        .expect("valid cached image response")
}

#[derive(Debug)]
struct PathError {
    status: StatusCode,
    message: String,
}

fn resolve_path(encoded: &str, cache_root: &Path) -> Result<PathBuf, PathError> {
    let bytes = URL_SAFE_NO_PAD.decode(encoded).map_err(|_| PathError {
        status: StatusCode::BAD_REQUEST,
        message: "Invalid cached image identifier".to_string(),
    })?;
    let path = String::from_utf8(bytes).map_err(|_| PathError {
        status: StatusCode::BAD_REQUEST,
        message: "Cached image identifier is not valid UTF-8".to_string(),
    })?;
    let root = cache_root.canonicalize().map_err(|error| PathError {
        status: StatusCode::NOT_FOUND,
        message: format!("Cache directory is unavailable: {error}"),
    })?;
    let image = PathBuf::from(path)
        .canonicalize()
        .map_err(|error| PathError {
            status: StatusCode::NOT_FOUND,
            message: format!("Cached image is unavailable: {error}"),
        })?;
    if !image.starts_with(&root) || !image.is_file() {
        return Err(PathError {
            status: StatusCode::FORBIDDEN,
            message: "Cached image is outside the application cache".to_string(),
        });
    }
    Ok(image)
}

fn content_type(path: &Path) -> &'static str {
    match path.extension().and_then(|ext| ext.to_str()) {
        Some("png") => "image/png",
        Some("webp") => "image/webp",
        Some("gif") => "image/gif",
        _ => "image/jpeg",
    }
}

fn error_response(status: StatusCode, message: String) -> Response<Cow<'static, [u8]>> {
    Response::builder()
        .status(status)
        .header("content-type", "text/plain; charset=utf-8")
        .body(Cow::Owned(message.into_bytes()))
        .expect("valid cached image error response")
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::time::{SystemTime, UNIX_EPOCH};

    #[test]
    fn only_resolves_files_inside_cache_root() {
        let nonce = SystemTime::now()
            .duration_since(UNIX_EPOCH)
            .unwrap()
            .as_nanos();
        let parent = std::env::temp_dir().join(format!("dwi-protocol-{nonce}"));
        let root = parent.join("cache");
        fs::create_dir_all(&root).unwrap();
        let inside = root.join("inside.jpg");
        let outside = parent.join("outside.jpg");
        fs::write(&inside, b"inside").unwrap();
        fs::write(&outside, b"outside").unwrap();

        let encoded_inside = URL_SAFE_NO_PAD.encode(inside.to_string_lossy().as_bytes());
        let encoded_outside = URL_SAFE_NO_PAD.encode(outside.to_string_lossy().as_bytes());

        assert_eq!(
            resolve_path(&encoded_inside, &root).unwrap(),
            inside.canonicalize().unwrap()
        );
        assert_eq!(
            resolve_path(&encoded_outside, &root).unwrap_err().status,
            StatusCode::FORBIDDEN
        );

        fs::remove_dir_all(parent).unwrap();
    }

    #[cfg(target_os = "windows")]
    #[test]
    fn windows_url_uses_webview_workaround_origin() {
        assert!(image_url(r"C:\cache\image.jpg").starts_with("http://wallpaper-cache.localhost/"));
    }
}
