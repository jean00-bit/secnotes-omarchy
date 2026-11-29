use ammonia::Builder;
use std::collections::HashSet;

const ALLOWED_TAGS: [&str; 9] = ["b", "i", "u", "s", "ul", "li", "br", "div", "p"];

/// Sanitiza HTML mantendo apenas as tags de formatação permitidas, sem atributos.
pub fn sanitize_html(input: &str) -> String {
    Builder::empty()
        .tags(ALLOWED_TAGS.iter().copied().collect::<HashSet<_>>())
        .clean_content_tags(["script", "style"].into_iter().collect::<HashSet<_>>())
        .link_rel(None)
        .clean(input)
        .to_string()
}

/// Texto simples para a lista: remove tags; limites de bloco e `<br>` viram `\n`.
pub fn preview_text(html: &str, max_chars: usize) -> String {
    let clean = sanitize_html(html);
    let mut out = String::new();
    let mut rest = clean.as_str();
    while let Some(lt) = rest.find('<') {
        out.push_str(&rest[..lt]);
        let Some(gt) = rest[lt..].find('>') else { break };
        let tag = &rest[lt + 1..lt + gt];
        let is_close = tag.starts_with('/');
        let name = tag.trim_start_matches('/');
        if name == "br" || (is_close && matches!(name, "div" | "p" | "li")) {
            out.push('\n');
        }
        rest = &rest[lt + gt + 1..];
    }
    out.push_str(rest);
    let decoded = out
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&nbsp;", " ")
        .replace("&amp;", "&");
    decoded.trim().chars().take(max_chars).collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn sanitize_strips_scripts_and_attributes() {
        assert_eq!(
            sanitize_html(r#"<b onclick="x">a</b><script>1</script><img src=x onerror=y>"#),
            "<b>a</b>"
        );
    }

    #[test]
    fn sanitize_keeps_allowed_formatting() {
        let s = "<ul><li><s>x</s></li></ul><p><u>y</u></p>";
        assert_eq!(sanitize_html(s), s);
    }

    #[test]
    fn preview_text_flattens() {
        assert_eq!(
            preview_text("<div>Comprar café</div><div>leite</div>", 100),
            "Comprar café\nleite"
        );
    }
}
