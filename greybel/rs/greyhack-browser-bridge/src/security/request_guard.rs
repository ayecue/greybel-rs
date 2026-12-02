/// Blocks every network request of a page. The free Ultralight edition never calls the network-request callback, so
/// the bridge enforces it with a Content-Security-Policy inside every page and by stopping main-frame navigations to
/// other schemes.
pub struct RequestGuard;

impl RequestGuard {
    /// Allows only local content. A policy in a `<meta>` element applies to the document and every document it
    /// writes or embeds, and a page can only add stricter policies, never relax or remove it.
    pub const CONTENT_SECURITY_POLICY: &str = "default-src 'none'; \
        script-src 'unsafe-inline' 'unsafe-eval' file: data: blob:; \
        style-src 'unsafe-inline' file: data:; \
        img-src file: data: blob:; \
        font-src file: data:; \
        media-src file: data: blob:; \
        connect-src 'none'; \
        frame-src 'none'; \
        child-src 'none'; \
        worker-src 'none'; \
        object-src 'none'; \
        form-action 'none'; \
        base-uri 'none'";
    /// Schemes a main frame may load: none of them reaches the network.
    const LOCAL_SCHEMES: [&str; 4] = ["file:", "about:", "data:", "blob:"];

    /// Places the policy and disabled DNS prefetching before any content of `html`: after a leading doctype, so the
    /// page retains its rendering mode.
    pub fn protect(html: &str) -> String {
        let head = format!(
            "<meta http-equiv=\"Content-Security-Policy\" content=\"{}\">\
             <meta http-equiv=\"x-dns-prefetch-control\" content=\"off\">",
            Self::CONTENT_SECURITY_POLICY
        );
        let position = Self::content_start(html);
        let mut page = String::with_capacity(html.len() + head.len());

        page.push_str(&html[..position]);
        page.push_str(&head);
        page.push_str(&html[position..]);

        page
    }

    /// Whether a main frame may load `url`.
    pub fn allows_navigation(url: &str) -> bool {
        let url = url.trim_start();

        Self::LOCAL_SCHEMES.iter().any(|scheme| {
            url.get(..scheme.len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case(scheme))
        })
    }

    /// The offset after a byte order mark, whitespace, comments and a doctype that start `html`, or 0 without a
    /// doctype.
    fn content_start(html: &str) -> usize {
        let mut position = html
            .strip_prefix('\u{feff}')
            .map_or(0, |_| '\u{feff}'.len_utf8());

        loop {
            position += html[position..].len() - html[position..].trim_start().len();

            let remainder = &html[position..];

            if remainder.starts_with("<!--") {
                match remainder.find("-->") {
                    Some(end) => position += end + "-->".len(),
                    None => return 0,
                }
            } else if remainder
                .get(.."<!doctype".len())
                .is_some_and(|prefix| prefix.eq_ignore_ascii_case("<!doctype"))
            {
                return remainder.find('>').map_or(0, |end| position + end + 1);
            } else {
                return 0;
            }
        }
    }
}
