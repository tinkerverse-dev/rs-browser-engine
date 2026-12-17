use std::env;
use std::fs;

use rs_browser_engine::render;

fn main() {
    let html = r#"
    <div id="page">
      <div class="card"><h1>HELLO</h1><p>WORLD</p></div>
    </div>
    "#;
    let css = r#"
    #page { width: 320px; background-color: #ffffff; padding: 10px; }
    .card { width: 200px; margin: 12px auto; padding: 8px; border: 2px solid #1e3a8a; background-color: #2563eb; color: #ffffff; }
    "#;

    let canvas = render(html, css, 360, 120);
    if let Some(out_path) = env::args().nth(1) {
        fs::write(&out_path, canvas.to_ppm_p6()).expect("write PPM output");
        println!("Wrote PPM render to {out_path}");
    } else {
        println!("{}", canvas.to_ascii(6, 6));
    }
}
