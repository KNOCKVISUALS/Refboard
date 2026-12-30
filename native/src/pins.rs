// Pinterest shows small copies of its pictures. This finds the larger ones, and the picture of a pin.

/// A dropped thing with this type has web addresses as its name, one on each line, the best first.
/// Its bytes, if any, are for when none of them works.
pub const ADDRESS: &str = "text/uri-list";

const PICTURES: &str = "https://i.pinimg.com/";

/// The addresses to try for a picture, the largest first and the given one last.
/// `near` is the text the address came from. It can name the original, which can have another file type.
pub fn sizes(url: &str, near: &str) -> Vec<String> {
    let mut out = Vec::new();
    let parts = url.strip_prefix(PICTURES).and_then(|r| r.split_once('/')).filter(|(size, _)| *size != "originals");
    if let Some((size, path)) = parts {
        let stem = path.rsplit_once('.').map_or(path, |(s, _)| s);
        let start = format!("{PICTURES}originals/{stem}.");
        let named = near.split_once(&start).map(|(_, r)| r.chars().take_while(char::is_ascii_alphanumeric).collect::<String>());
        out.push(match named {
            Some(ext) if !ext.is_empty() => start + &ext,
            _ => format!("{PICTURES}originals/{path}"),
        });
        let width: String = size.chars().take_while(char::is_ascii_digit).collect();
        if width.parse().is_ok_and(|w: u32| w < 736) {
            out.push(format!("{PICTURES}736x/{path}"));
        }
    }
    out.push(url.to_string());
    out
}

/// True for the page of one pin, in any country: `https://in.pinterest.com/pin/123/`.
pub fn is_pin(url: &str) -> bool {
    let Some((host, path)) = url.strip_prefix("https://").and_then(|r| r.split_once('/')) else { return false };
    let labels: Vec<&str> = host.split('.').collect();
    let site = labels.iter().position(|l| *l == "pinterest").map(|i| &labels[i + 1..]);
    let known = site.is_some_and(|end| matches!(end.len(), 1 | 2) && end.iter().all(|l| matches!(l.len(), 2 | 3)));
    known && path.strip_prefix("pin/").is_some_and(|id| !id.is_empty() && !id.starts_with(['/', '?', '#']))
}

/// The picture that the page of a pin names as its own.
pub fn picture_on(page: &str) -> Option<String> {
    page.split("<meta").skip(1).find_map(|m| {
        let tag = m.split_once('>')?.0;
        if !tag.contains("\"og:image\"") {
            return None;
        }
        let url = tag.split_once("content=\"")?.1.split_once('"')?.0;
        url.starts_with(PICTURES).then(|| url.to_string())
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_largest_size_comes_first_and_the_given_one_last() {
        let url = "https://i.pinimg.com/236x/aa/ed/d5/x1.jpg";
        let set = format!("{url} 1x, https://i.pinimg.com/originals/aa/ed/d5/x1.png 4x");
        let mid = "https://i.pinimg.com/736x/aa/ed/d5/x1.jpg";
        assert_eq!(sizes(url, &set), ["https://i.pinimg.com/originals/aa/ed/d5/x1.png", mid, url]);
        assert_eq!(sizes(url, ""), ["https://i.pinimg.com/originals/aa/ed/d5/x1.jpg", mid, url]);
        assert_eq!(sizes(mid, "").len(), 2);
        assert_eq!(sizes("https://i.pinimg.com/originals/a/x.png", "").len(), 1);
        assert_eq!(sizes("https://example.com/236x/a.jpg", ""), ["https://example.com/236x/a.jpg"]);
    }

    #[test]
    fn only_the_page_of_a_pin_is_a_pin() {
        for url in ["https://www.pinterest.com/pin/12/", "https://in.pinterest.com/pin/a-cat--12", "https://pinterest.co.uk/pin/12/"] {
            assert!(is_pin(url), "{url}");
        }
        for url in [
            "https://www.pinterest.com/ideas/",
            "https://www.pinterest.com/pin/",
            "https://pinterest.example.com/pin/12/",
            "https://example.com/pinterest.com/pin/12/",
            "http://www.pinterest.com/pin/12/",
        ] {
            assert!(!is_pin(url), "{url}");
        }
    }

    #[test]
    fn a_pin_page_names_its_picture() {
        let page = "<meta content=\"920\" property=\"og:image:height\"/><meta content=\"https://i.pinimg.com/736x/a/b.jpg\" name=\"og:image\" property=\"og:image\"/>";
        assert_eq!(picture_on(page).as_deref(), Some("https://i.pinimg.com/736x/a/b.jpg"));
        assert_eq!(picture_on(&page.replace("i.pinimg.com", "example.com")), None);
        assert_eq!(picture_on("<meta"), None);
    }
}
