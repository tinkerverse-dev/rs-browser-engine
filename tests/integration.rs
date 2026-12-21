use std::fs;
use std::process::Command;
use std::time::{SystemTime, UNIX_EPOCH};

use rs_browser_engine::css::parse_css;
use rs_browser_engine::html::parse_html;
use rs_browser_engine::layout::{layout_tree, Dimensions, Rect};
use rs_browser_engine::painter::build_display_list;
use rs_browser_engine::render;
use rs_browser_engine::style::style_tree;

#[test]
fn html_entities_and_dom_queries() {
    let doc = parse_html(
        r#"<div id="app" class="shell"><p class="note">5 &lt; 10 &amp; &quot;ok&quot;</p><span class="note">hi</span></div>"#,
    );
    let app = doc.get_element_by_id("app").unwrap();
    assert_eq!(doc.get_elements_by_class_name("note").len(), 2);
    assert_eq!(
        app.get_elements_by_tag_name("p")[0].text_content(),
        "5 < 10 & \"ok\""
    );
}

#[test]
fn css_specificity_descendant_shorthand_and_inheritance() {
    let dom = parse_html(r#"<div id="wrap"><p class="lead">Text</p></div>"#);
    let css = parse_css(
        r#"
        #wrap { color: navy; padding: 4px 8px; }
        div p.lead { color: #ff0000; }
        p { color: green; }
        "#,
    );
    let styled = style_tree(&dom, &css);
    let p = &styled.children[0];
    let col = p.color_or("color", None).unwrap();
    assert_eq!((col.r, col.g, col.b), (255, 0, 0));
    assert_eq!(styled.value("padding-left").unwrap().to_px(), 8.0);
    assert_eq!(styled.value("padding-top").unwrap().to_px(), 4.0);
}

#[test]
fn layout_margin_auto_centering_and_vertical_margin_collapse() {
    let dom = parse_html(r#"<div id="parent"><div id="a"></div><div id="b"></div></div>"#);
    let css = parse_css(
        r#"
        #parent { width: 400px; }
        #a { width: 100px; height: 20px; margin: 10px auto 30px auto; }
        #b { width: 100px; height: 20px; margin-top: 20px; margin-bottom: 5px; }
        "#,
    );
    let styled = style_tree(&dom, &css);
    let vp = Dimensions {
        content: Rect {
            x: 0.0,
            y: 0.0,
            width: 400.0,
            height: 400.0,
        },
        ..Dimensions::default()
    };
    let layout = layout_tree(&styled, vp).unwrap();
    let box_a = &layout.children[0];
    let box_b = &layout.children[1];

    // #a centered inside 400px parent: left margin = (400 - 100) / 2 = 150
    assert!((box_a.dimensions.content.x - 150.0).abs() < 0.01);
    // Vertical margin between #a (bottom=30) and #b (top=20) collapses to max(30,20)=30
    // #a starts at y=10, ends at y=30, + collapsed 30 => #b content.y = 60
    assert!((box_b.dimensions.content.y - 60.0).abs() < 0.01);
    let display = build_display_list(&layout);
    assert!(display.is_empty());
}

#[test]
fn software_rasterizer_produces_valid_ppm_and_ascii() {
    let canvas = render(
        r#"<div id="box">HELLO</div>"#,
        r#"#box { width: 160px; height: 40px; background-color: #2563eb; color: #ffffff; }"#,
        200,
        60,
    );
    let ppm = canvas.to_ppm_p6();
    assert!(ppm.starts_with(b"P6\n200 60\n255\n"));
    let p3 = canvas.to_ppm_p3();
    assert!(p3.starts_with("P3\n200 60\n255\n"));
    let ascii = canvas.to_ascii(4, 4);
    assert!(!ascii.trim().is_empty());
}

#[test]
fn universal_selector_rgba_borders_and_malformed_markup_render_safely() {
    let canvas = render(
        r#"<!DOCTYPE html><!-- banner --><div id="card"><span>OK &#x21;</div>"#,
        r#"
        * { padding: 4px; }
        #card { width: 100px; height: 40px; border: 2px solid #000; background-color: rgba(0, 0, 255, 0.5); color: #fff; }
        "#,
        120,
        60,
    );
    // Top-left pixel is the 2px black border.
    assert_eq!(
        (canvas.pixels[0].r, canvas.pixels[0].g, canvas.pixels[0].b),
        (0, 0, 0)
    );
    // Interior pixel blends 50% blue over white -> high blue, mid red/green.
    let inside = canvas.pixels[3 * 120 + 3];
    assert!(inside.b > inside.r && inside.r > 100);
}

#[test]
fn cli_binary_renders_ascii_and_writes_ppm_file() {
    let bin = env!("CARGO_BIN_EXE_rs-browser-engine");

    let ascii_out = Command::new(bin).output().unwrap();
    assert!(ascii_out.status.success());
    assert!(!String::from_utf8(ascii_out.stdout)
        .unwrap()
        .trim()
        .is_empty());

    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .unwrap()
        .as_nanos();
    let ppm_path =
        std::env::temp_dir().join(format!("rs_browser_cli_{}_{nanos}.ppm", std::process::id()));
    let file_out = Command::new(bin).arg(&ppm_path).output().unwrap();
    assert!(file_out.status.success());
    let bytes = fs::read(&ppm_path).unwrap();
    let _ = fs::remove_file(&ppm_path);
    assert!(bytes.starts_with(b"P6\n360 120\n255\n"));
    assert_eq!(bytes.len(), "P6\n360 120\n255\n".len() + 360 * 120 * 3);
}
