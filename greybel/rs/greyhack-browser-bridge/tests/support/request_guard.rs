use greyhack_browser_bridge::renderer::RequestGuard;

/// The elements [`RequestGuard::protect`] places in a page.
pub fn protection_head() -> String {
    format!(
        "<meta http-equiv=\"Content-Security-Policy\" content=\"{}\">\
         <meta http-equiv=\"x-dns-prefetch-control\" content=\"off\">",
        RequestGuard::CONTENT_SECURITY_POLICY
    )
}
