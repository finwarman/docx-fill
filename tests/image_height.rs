mod common;

use std::sync::Arc;
use common::document;
use docx_fill::{FillHooks, FillOptions, Image, ImageSize, PackageTemplate};
use serde_json::{Value, json};

struct TallImage;

impl FillHooks for TallImage {
    fn image(&mut self, _part: &str, _value: &Value) -> Option<Image> {
        Some(Image { key: "tall".into(), bytes: Arc::from([0_u8]), extension: "png".into(), width: 1.0, height: 8.0 })
    }
}

#[test]
fn insets_height_limited_images() {
    let xml = document("<w:p><w:r><w:t>{%photo}</w:t></w:r></w:p><w:sectPr><w:pgSz w:w=\"12240\" w:h=\"15840\"/><w:pgMar w:top=\"1440\" w:bottom=\"1440\" w:left=\"1440\" w:right=\"1440\"/></w:sectPr>");
    let template = PackageTemplate::parse([("word/document.xml".into(), xml.into_bytes())], &FillOptions::default()).unwrap();
    let parts = template.render_with(&json!({ "photo": "tall" }), &mut TallImage);
    let (_, xml) = parts.iter().find(|(name, _)| name == "word/document.xml").unwrap();
    let xml = String::from_utf8_lossy(xml);

    // Nine inches of page height, inset by 5%, with the 1:8 ratio unchanged.
    assert!(xml.contains("<wp:extent cx=\"977265\" cy=\"7818120\"/>"), "{xml}");
}

struct WideImage(Option<ImageSize>);

impl FillHooks for WideImage {
    fn image(&mut self, _part: &str, _value: &Value) -> Option<Image> {
        Some(Image { key: "wide".into(), bytes: Arc::from([0_u8]), extension: "png".into(), width: 4.0, height: 3.0 })
    }

    fn image_size(&mut self, _part: &str, _value: &Value, _image: &Image) -> Option<ImageSize> { self.0 }
}

fn photo_table(row: &str, cell: &str, paragraph: &str) -> String {
    format!("<w:tbl><w:tr><w:trPr>{row}</w:trPr><w:tc><w:tcPr><w:tcW w:w=\"6000\" w:type=\"dxa\"/>{cell}</w:tcPr><w:p><w:pPr>{paragraph}</w:pPr><w:r><w:t>{{%photo}}</w:t></w:r></w:p></w:tc></w:tr></w:tbl>")
}

fn fill_photo(body: &str, size: Option<ImageSize>) -> String {
    let template = PackageTemplate::parse([("word/document.xml".into(), document(body).into_bytes())], &FillOptions::default()).unwrap();
    let parts = template.render_with(&json!({ "photo": true }), &mut WideImage(size));
    String::from_utf8(parts.into_iter().find(|(name, _)| name == "word/document.xml").unwrap().1.into_owned()).unwrap()
}

#[test]
fn fits_exact_row_height() {
    let body = photo_table("<w:trHeight w:val=\"3000\" w:hRule=\"exact\"/>", "", "");
    let xml = fill_photo(&body, None);

    assert!(xml.contains("<wp:extent cx=\"2413000\" cy=\"1809750\"/>"), "{xml}");
    assert!(xml.contains("<w:trHeight w:val=\"3000\" w:hRule=\"exact\"/>"));
}

#[test]
fn reserves_cell_paragraph_space() {
    let body = photo_table("<w:trHeight w:val=\"3000\" w:hRule=\"exact\"/>", "<w:tcMar><w:top w:w=\"120\" w:type=\"dxa\"/><w:bottom w:w=\"180\" w:type=\"dxa\"/></w:tcMar>", "<w:spacing w:before=\"150\" w:after=\"300\"/>");
    let xml = fill_photo(&body, None);

    assert!(xml.contains("<wp:extent cx=\"1809750\" cy=\"1357313\"/>"), "{xml}");
}

#[test]
fn cell_overrides_table_margins() {
    let body = photo_table("<w:trHeight w:val=\"3000\" w:hRule=\"exact\"/>", "<w:tcMar><w:top w:w=\"0\" w:type=\"dxa\"/></w:tcMar>", "")
        .replacen("<w:tbl>", "<w:tbl><w:tblPr><w:tblCellMar><w:top w:w=\"180\" w:type=\"dxa\"/><w:bottom w:w=\"120\" w:type=\"dxa\"/></w:tblCellMar></w:tblPr>", 1);
    let xml = fill_photo(&body, None);

    assert!(xml.contains("<wp:extent cx=\"2316480\" cy=\"1737360\"/>"), "{xml}");
}

#[test]
fn minimum_and_auto_rows_grow() {
    for row in ["", "<w:trHeight w:val=\"3000\"/>", "<w:trHeight w:val=\"3000\" w:hRule=\"atLeast\"/>", "<w:trHeight w:val=\"3000\" w:hRule=\"auto\"/>"] {
        let xml = fill_photo(&photo_table(row, "", ""), None);
        assert!(xml.contains("<wp:extent cx=\"3619500\" cy=\"2714625\"/>"), "{xml}");
    }
}

#[test]
fn nested_ignores_outer_row() {
    let inner = photo_table("", "", "");
    let body = format!("<w:tbl><w:tr><w:trPr><w:trHeight w:val=\"3000\" w:hRule=\"exact\"/></w:trPr><w:tc>{inner}<w:p/></w:tc></w:tr></w:tbl>");
    let xml = fill_photo(&body, None);

    assert!(xml.contains("<wp:extent cx=\"3619500\" cy=\"2714625\"/>"), "{xml}");
}

#[test]
fn explicit_size_bypasses_row() {
    let body = photo_table("<w:trHeight w:val=\"3000\" w:hRule=\"exact\"/>", "", "");
    let xml = fill_photo(&body, ImageSize::pixels(400.0, 300.0));

    assert!(xml.contains("<wp:extent cx=\"3810000\" cy=\"2857500\"/>"), "{xml}");
}

#[test]
fn exact_rows_keep_width_limit() {
    let body = photo_table("<w:trHeight w:val=\"9000\" w:hRule=\"exact\"/>", "", "");
    let xml = fill_photo(&body, None);

    assert!(xml.contains("<wp:extent cx=\"3619500\" cy=\"2714625\"/>"), "{xml}");
}

#[test]
fn ignores_old_row_spacing() {
    let row = "<w:trHeight w:val=\"3000\" w:hRule=\"exact\"/><w:trPrChange><w:trPr><w:trHeight w:val=\"600\" w:hRule=\"exact\"/></w:trPr></w:trPrChange>";
    let paragraph = "<w:pPrChange><w:pPr><w:spacing w:before=\"1800\"/></w:pPr></w:pPrChange>";
    let cell = "<w:tcPrChange><w:tcPr><w:vMerge w:val=\"restart\"/></w:tcPr></w:tcPrChange>";
    let xml = fill_photo(&photo_table(row, cell, paragraph), None);

    assert!(xml.contains("<wp:extent cx=\"2413000\" cy=\"1809750\"/>"), "{xml}");
}

#[test]
fn textbox_ignores_outer_row() {
    let textbox = "<w:p><w:r><w:pict><v:shape><v:textbox><w:txbxContent><w:p><w:r><w:t>{%photo}</w:t></w:r></w:p></w:txbxContent></v:textbox></v:shape></w:pict></w:r></w:p>";
    let body = format!("<w:tbl><w:tr><w:trPr><w:trHeight w:val=\"3000\" w:hRule=\"exact\"/></w:trPr><w:tc><w:tcPr><w:tcW w:w=\"6000\" w:type=\"dxa\"/></w:tcPr>{textbox}</w:tc></w:tr></w:tbl>");
    let xml = fill_photo(&body, None);

    assert!(xml.contains("<wp:extent cx=\"3619500\" cy=\"2714625\"/>"), "{xml}");
}

#[test]
fn vertical_merge_keeps_width() {
    let body = photo_table("<w:trHeight w:val=\"3000\" w:hRule=\"exact\"/>", "<w:vMerge w:val=\"restart\"/>", "")
        .replace("</w:tbl>", "<w:tr><w:trPr><w:trHeight w:val=\"3000\" w:hRule=\"exact\"/></w:trPr><w:tc><w:tcPr><w:tcW w:w=\"6000\" w:type=\"dxa\"/><w:vMerge/></w:tcPr><w:p/></w:tc></w:tr></w:tbl>");
    let xml = fill_photo(&body, None);

    assert!(xml.contains("<wp:extent cx=\"3619500\" cy=\"2714625\"/>"), "{xml}");
}
