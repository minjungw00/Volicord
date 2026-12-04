/// Inspect literal code content in actual consumer HTML, independently of the
/// lexer. Browser controls additionally check real parsed DOM/copy behavior.
pub fn code_texts(html: &str) -> Vec<String> {
    // Head templates can contain empty loading slots. They are inert.
    let html = html.split_once("</head>").map_or(html, |(_, body)| body);
    html.split("<code ")
        .skip(1)
        .map(|section| {
            let content = section
                .split_once('>')
                .expect("code attributes")
                .1
                .split_once("</code>")
                .expect("code closing tag")
                .0;
            let mut text = String::new();
            let mut tag = false;
            for c in content.chars() {
                match c {
                    '<' => tag = true,
                    '>' if tag => tag = false,
                    _ if !tag => text.push(c),
                    _ => {}
                }
            }
            decoded_html_text(&text)
        })
        .collect()
}

pub fn decoded_html_text(text: &str) -> String {
    text.replace("&#13;", "\r")
        .replace("&lt;", "<")
        .replace("&gt;", ">")
        .replace("&quot;", "\"")
        .replace("&#39;", "'")
        .replace("&amp;", "&")
}
