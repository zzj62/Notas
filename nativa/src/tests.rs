use super::*;
const MIXED: &str = r#"<p>Árbol &amp; <strong>雪</strong></p><table><tr><th>Título</th></tr><tr><td>SECRETO</td></tr></table><ol start="3"><li><span style="font-weight:700;text-decoration:underline">Paso</span></li></ol><table><tr><td>Dos</td></tr></table><a href="https://example.org/hola">Fin</a><script>mal</script><div hidden>mal</div><a href="file:///example">.</a>"#;
#[test]
fn mixed_html() {
    let d = html::clipboard_html(MIXED);
    assert_eq!(d.text, "Árbol & 雪\n3. Paso\nFin.");
    assert_eq!(
        d.blocks,
        vec![
            ("Árbol & 雪".len(), "table-0".into()),
            ("Árbol & 雪\n3. Paso".len(), "table-1".into())
        ]
    );
    assert_eq!(d.headers, [0]);
    assert!(
        d.styles
            .iter()
            .any(|(a, b, s)| s == "u" && &d.text[*a..*b] == "Paso")
    );
    assert!(d.export(true).contains("https://example.org/hola"));
    assert!(!d.export(true).contains("file:///"));
    assert_eq!(
        html::clipboard_html("<ul><li><input type=checkbox checked>Hecho</li></ul>").text,
        "●  Hecho"
    );
}
#[test]
fn private_editor_roundtrip() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    setup(&ctx);
    let mut a = sample(&ctx);
    a.dir = dir.path().to_owned();
    a.db.notes[0].doc = Doc {
        text: "éabc!".into(),
        ..Default::default()
    };
    a.input = "clave".into();
    a.submit("lock").unwrap();
    a.input = "incorrecta".into();
    assert!(a.submit("unlock").is_err());
    assert!(a.private_view.is_none());
    a.input = "clave".into();
    a.submit("unlock").unwrap();
    a.cursor = [1, 4];
    assert!(a.paste_html(MIXED));
    let d = a.private_view.as_ref().unwrap().doc.clone();
    assert_eq!(d.tables.len(), 2);
    assert_eq!(d.text, format!("é{}!", html::clipboard_html(MIXED).text));
    a.act("undo", &ctx);
    assert_eq!(a.private_view.as_ref().unwrap().doc.text, "éabc!");
    a.act("redo", &ctx);
    frame(&mut a, &ctx, vec![]);
    frame(&mut a, &ctx, vec![Event::Text("OTROSECRETO".to_string())]);
    assert!(
        a.private_view
            .as_ref()
            .unwrap()
            .doc
            .text
            .contains("OTROSECRETO")
    );
    a.select(1);
    assert!(a.private_view.is_none() && a.private_edit.is_none());
    assert!(a.save());
    for file in ["biblioteca.json", "anterior.json"] {
        assert!(
            !fs::read_to_string(dir.path().join(file))
                .unwrap()
                .contains("SECRETO")
        )
    }
    a.select(0);
    a.submit("unlock").unwrap();
    let n = a.private_view.as_ref().unwrap();
    assert!(n.doc.text.contains("OTROSECRETO"));
    assert_eq!(n.doc.tables, d.tables);
    let _ = ctx.run(
        RawInput {
            events: vec![Event::Key {
                key: Key::Escape,
                physical_key: None,
                pressed: true,
                repeat: false,
                modifiers: Default::default(),
            }],
            ..Default::default()
        },
        |ctx| a.shortcut(ctx),
    );
    assert!(a.private_view.is_none());
}
fn frame(app: &mut App, ctx: &Context, events: Vec<Event>) {
    let _ = ctx.run(
        RawInput {
            screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1350., 800.))),
            events,
            ..Default::default()
        },
        |ctx| {
            let p = palette(false);
            CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                if app.desk {
                    app.file_ui(ui, p)
                } else {
                    app.panels(ui, p)
                }
            });
            if !app.action.is_empty() {
                let a = std::mem::take(&mut app.action);
                app.act(&a, ctx)
            }
            app.modal(ctx)
        },
    );
}
fn click(app: &mut App, c: &Context, x: f32, y: f32) {
    let pos = pos2(x, y);
    frame(app, c, vec![Event::PointerMoved(pos)]);
    for pressed in [true, false] {
        frame(
            app,
            c,
            vec![Event::PointerButton {
                pos,
                button: PointerButton::Primary,
                pressed,
                modifiers: Default::default(),
            }],
        )
    }
    frame(app, c, vec![])
}
#[test]
fn edit_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    setup(&ctx);
    let mut a = App {
        db: Db::demo(),
        dir: dir.path().to_owned(),
        folder: "*".into(),
        icons: Icons::new(&ctx),
        zoom: 1.,
        ..Default::default()
    };
    frame(&mut a, &ctx, vec![]);
    frame(&mut a, &ctx, vec![]);
    click(&mut a, &ctx, 543., 30.);
    assert_eq!(a.db.notes.len(), 10);
    frame(&mut a, &ctx, vec![Event::Text("Mi título".into())]);
    assert_eq!(a.db.notes[9].title(), "Mi título");
    assert!(a.dirty.is_some());
    assert!(a.save());
    let read: Db =
        serde_json::from_slice(&fs::read(dir.path().join("biblioteca.json")).unwrap()).unwrap();
    assert_eq!(read.notes[9].title(), "Mi título");
    click(&mut a, &ctx, 599., 30.);
    assert_eq!(a.dialog, "Aa");
    a.dialog.clear();
    frame(&mut a, &ctx, vec![]);
    frame(&mut a, &ctx, vec![]);
    click(&mut a, &ctx, 310., 175.);
    assert_eq!(a.idx, 0);
    let old = a.db.notes[0].doc.text.clone();
    click(&mut a, &ctx, 508., 378.);
    assert_ne!(old, a.db.notes[0].doc.text);
}
#[test]
fn file_edit() {
    let temp = tempfile::tempdir().unwrap();
    let path = temp.path().join("Mi reunión.txt");
    fs::write(&path, "Primera\r\n").unwrap();
    let ctx = Context::default();
    setup(&ctx);
    let mut a = App {
        files: files::Files::new(temp.path().join("data")),
        zoom: 1.,
        ..Default::default()
    };
    a.open(vec![path.clone(), path.clone()]);
    assert_eq!(a.tabs.len(), 1);
    frame(&mut a, &ctx, vec![]);
    frame(&mut a, &ctx, vec![Event::Text("España".into())]);
    assert!(a.tabs[0].dirty);
    a.act("close", &ctx);
    assert_eq!(a.dialog, "discard");
    a.dialog.clear();
    assert!(a.write_tab(false));
    assert_eq!(fs::read_to_string(&path).unwrap(), "Primera\r\nEspaña");
    a.act("convert", &ctx);
    assert_eq!(a.db.notes[0].title(), "Mi reunión.txt");
}
#[test]
fn pdf() {
    if let Ok(bytes) = fs::read("../.tools/pages.pdf") {
        for page in 0..2 {
            let (png, total) = pdf::render(&bytes, page).unwrap();
            assert_eq!(total, 2);
            assert!(image::load_from_memory(&png).is_ok())
        }
    }
}

#[test]
fn export_safe() {
    let d = Doc::html("<h1>Título</h1><div><b>Texto</b> &lt;script&gt;</div>");
    let page = d.export(true);
    assert!(page.contains("<b>Texto</b>"));
    assert!(page.contains("&lt;script&gt;"));
    assert!(!page.contains("<script>"));
}

#[test]
fn locked_preview_does_not_change_storage() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App {
        db: Db::demo(),
        dir: dir.path().to_owned(),
        input: "prueba".into(),
        ..Default::default()
    };
    app.submit("lock").unwrap();
    app.submit("unlock").unwrap();
    assert!(
        app.private_view
            .as_ref()
            .unwrap()
            .doc
            .text
            .starts_with("Kyoto")
    );
    assert!(app.db.notes[0].vault.is_some());
    for f in ["biblioteca.json", "anterior.json"] {
        assert!(
            !fs::read_to_string(dir.path().join(f))
                .unwrap()
                .contains("Kyoto")
        )
    }
}

#[test]
#[ignore = "Medición manual de CPU de la interfaz, sin GPU ni disco"]
fn measure_ui() {
    let ctx = Context::default();
    setup(&ctx);
    let mut a = App {
        db: Db::demo(),
        folder: "*".into(),
        icons: Icons::new(&ctx),
        zoom: 1.,
        ..Default::default()
    };
    let mut n = a.db.notes[0].clone();
    n.doc.text = n.doc.text.repeat(8);
    for i in 0..500 {
        n.id = format!("sample-{i}");
        a.db.notes.push(n.clone())
    }
    for _ in 0..8 {
        frame(&mut a, &ctx, vec![])
    }
    let mut times = vec![];
    for i in 0..120 {
        let start = Instant::now();
        frame(
            &mut a,
            &ctx,
            vec![Event::PointerMoved(pos2(510. + i as f32, 140.))],
        );
        times.push(start.elapsed().as_micros())
    }
    times.sort();
    println!("Mediana {} us, p95 {} us", times[60], times[114]);
}

fn reopen_library(dir: &std::path::Path) -> App {
    let mut app = App {
        dir: dir.to_owned(),
        db: Db::load(dir).unwrap(),
        folder: "*".into(),
        zoom: 1.,
        ..Default::default()
    };
    app.start_library();
    app
}

#[test]
fn startup_skips_deleted_first_record_and_preserves_trash() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    let mut demo = Db::demo();
    let kyoto = demo.notes[0].id.clone();
    demo.notes[0].pin = true;
    demo.save(dir.path()).unwrap();
    let mut app = reopen_library(dir.path());
    assert_eq!(app.db.notes[app.idx].id, kyoto);
    app.act("trash", &ctx);
    let next = app.db.notes[app.idx].id.clone();
    assert_ne!(next, kyoto);
    assert!(app.save());
    drop(app);
    let mut app = reopen_library(dir.path());
    assert_eq!(app.db.notes[app.idx].id, next);
    assert_eq!(app.visible().first(), Some(&app.idx));
    assert!(app.dirty.is_none());
    app.filter("!".into());
    assert_eq!(app.db.notes[app.idx].id, kyoto);
    app.act("trash", &ctx);
    assert!(app.save());
    let restored = reopen_library(dir.path());
    assert_eq!(restored.db.notes[restored.idx].id, kyoto);
}

#[test]
fn startup_empty_and_all_deleted_libraries_stay_empty() {
    let dir = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    setup(&ctx);
    let mut app = reopen_library(dir.path());
    assert!(app.db.notes.is_empty());
    assert_eq!(app.idx, usize::MAX);
    app.icons = Icons::new(&ctx);
    frame(&mut app, &ctx, vec![]);
    assert!(app.save());
    let mut app = reopen_library(dir.path());
    assert!(app.db.notes.is_empty());
    app.act("new", &ctx);
    assert_eq!(app.db.notes.len(), 1);
    app.act("trash", &ctx);
    assert!(app.save());
    let mut app = reopen_library(dir.path());
    assert_eq!(app.idx, usize::MAX);
    assert!(app.index.rows.is_empty());
    assert_eq!(app.db.notes.len(), 1);
    assert!(app.db.notes[0].deleted);
    app.icons = Icons::new(&ctx);
    frame(&mut app, &ctx, vec![]);
    app.act("new", &ctx);
    assert!(!app.db.notes[app.idx].deleted);
}

#[test]
fn startup_uses_list_order_and_rechecks_selection_after_sync() {
    let dir = tempfile::tempdir().unwrap();
    let mut db = Db::demo();
    db.notes[2].time = db.notes[0].time + 1;
    db.save(dir.path()).unwrap();
    let mut app = reopen_library(dir.path());
    assert_eq!(app.idx, 2);
    app.select_visible(Some(1));
    assert_eq!(app.idx, 1);
    app.db.notes[1].deleted = true;
    app.index = Default::default();
    app.select_visible(Some(1));
    assert_eq!(app.idx, 2);
}

#[test]
fn startup_does_not_replace_a_damaged_library() {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("biblioteca.json");
    fs::write(&path, b"{").unwrap();
    assert!(Db::load(dir.path()).is_err());
    assert_eq!(fs::read(path).unwrap(), b"{");
}

fn sample(ctx: &Context) -> App {
    setup(ctx);
    let mut a = App {
        db: Db::demo(),
        folder: "*".into(),
        icons: Icons::new(ctx),
        zoom: 1.,
        ..Default::default()
    };
    frame(&mut a, ctx, vec![]);
    frame(&mut a, ctx, vec![]);
    a
}
#[test]
fn collapse_preserves_text_and_layout() {
    let ctx = Context::default();
    let mut a = sample(&ctx);
    let before = a.db.notes[0].doc.clone();
    click(&mut a, &ctx, 485., 153.);
    assert_eq!(a.rich.folded.len(), 1);
    assert!(a.db.notes[0].doc == before);
    click(&mut a, &ctx, 485., 153.);
    assert!(a.rich.folded.is_empty());
}
#[test]
fn edit_inline_table() {
    let ctx = Context::default();
    let mut a = sample(&ctx);
    a.db.notes[0].doc = Doc::html("<h1>Plan de viaje</h1><h2>Kioto</h2>Reservas de primavera");
    a.cursor = [25, 25];
    a.act("table", &ctx);
    a.db.notes[0].doc.text.push_str("\nAfternoon itinerary");
    frame(&mut a, &ctx, vec![]);
    frame(&mut a, &ctx, vec![]);
    click(&mut a, &ctx, 560., 220.);
    frame(&mut a, &ctx, vec![Event::Text("Place".into())]);
    assert_eq!(a.db.notes[0].doc.tables[0][0][0], "Place");
    assert!(a.db.notes[0].doc.text.ends_with("Afternoon itinerary"));
    let d = &mut a.db.notes[0].doc;
    table::apply(d, (0, 0, 0), "header");
    table::apply(d, (0, 0, 0), "row");
    d.tables[0][1][0] = "Zúrich".into();
    d.tables[0][2][0] = "Almería".into();
    table::apply(d, (0, 1, 0), "asc");
    assert_eq!(d.tables[0][0][0], "Place");
    assert_eq!(d.tables[0][1][0], "Almería");
}
#[test]
fn protected_old_snapshot() {
    let temp = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    let mut a = sample(&ctx);
    a.dir = temp.path().to_owned();
    a.dirty = Some(Instant::now() - Duration::from_secs(2));
    a.autosave(&ctx);
    assert!(a.writer.is_some());
    a.input = "clave".into();
    a.submit("lock").unwrap();
    assert!(a.writer.is_none());
    for f in ["biblioteca.json", "anterior.json"] {
        assert!(!fs::read_to_string(a.dir.join(f)).unwrap().contains("Kyoto"))
    }
}
#[test]
fn smart_filters_and_tags() {
    let mut db = Db::demo();
    let folder = db.folders.iter_mut().find(|f| f.id == "Viajes").unwrap();
    folder.name = "Viajes".into();
    assert_eq!(folder.display_name(), "Travel");
    assert_eq!(folder.name, "Viajes");
    db.notes[0].doc.text.push_str(" #viajes #Japón");
    assert!(!db.matches(&db.notes[0], "#viaje"));
    assert!(db.matches(&db.notes[0], "#viajes #japón"));
    db.folders.push(Folder {
        id: "f".into(),
        rule: "audio | #viajes pendientes".into(),
        ..Default::default()
    });
    assert!(db.matches(&db.notes[0], "f"));
    assert!(!db.matches(&db.notes[1], "f"));
    for rule in [
        "pending days:7 folder:Travel",
        "pendientes días:7 carpeta:Viajes",
    ] {
        db.folders.last_mut().unwrap().rule = rule.into();
        assert!(db.matches(&db.notes[0], "f"), "{rule}");
        assert!(!db.matches(&db.notes[1], "f"), "{rule}");
    }
}
#[test]
fn typed_lists() {
    for (s, prefix) in [
        ("1.  ir\n", "2.  "),
        ("9. cenar\n", "10.  "),
        ("[] ", "○  "),
        ("●  pan\n", "○  "),
        ("○  \n", "\n"),
    ] {
        assert_eq!(
            rich::auto_prefix(s, s.len(), s.ends_with('\n')).unwrap().1,
            prefix
        );
    }
}
#[test]
fn rich_paste_and_undo() {
    let d = windows_io::clipboard_html(
        "<!--StartFragment--><b>España</b><script>alert()</script><!--EndFragment-->",
    );
    assert_eq!(d.text, "España");
    assert_eq!(d.styles[0].1, "España".len());
    let ctx = Context::default();
    let mut app = sample(&ctx);
    app.db.notes[0].doc = d.clone();
    app.cursor = [1, 4];
    app.act("b", &ctx);
    assert_eq!(app.db.notes[0].doc.styles.len(), 2);
    app.act("undo", &ctx);
    assert!(app.db.notes[0].doc == d);
    app.act("redo", &ctx);
    assert_eq!(app.db.notes[0].doc.styles.len(), 2);
}

#[test]
fn migrate_with_files() {
    let tmp = tempfile::tempdir().unwrap();
    let src = tmp.path().join("NotasRust");
    let dst = tmp.path().join("Nativa");
    for p in [&src, &dst] {
        fs::create_dir_all(p.join("Adjuntos")).unwrap()
    }
    let key = "a".repeat(32);
    let name = format!("{key}.png");
    fs::write(src.join("Adjuntos").join(&name), b"sample").unwrap();
    let db = serde_json::json!({"folders":[{"id":"f","name":"Prueba"}],"notes":[{"id":"first","folder":"f","html":format!("<h1>Hola</h1><table><tr><td>Texto</td></tr></table><img src=\"/assets/{name}\" alt=\"nombre.png\">"),"history":[{"html":"Hola","time":2}]}]});
    let raw = serde_json::to_vec(&db).unwrap();
    fs::write(src.join("notas.json"), &raw).unwrap();
    let mut app = App {
        dir: dst,
        ..Default::default()
    };
    app.import_legacy(src.clone()).unwrap();
    let n = &app.db.notes[0];
    assert_eq!(n.doc.tables[0][0][0], "Texto");
    assert_eq!(n.doc.files[0].1, "nombre.png");
    assert_eq!(n.history.len(), 1);
    assert!(app.import_legacy(src.clone()).is_err());
    assert_eq!(raw, fs::read(src.join("notas.json")).unwrap());
}

#[test]
fn edits_stay_encrypted() {
    let dir = tempfile::tempdir().unwrap();
    let mut app = App {
        db: Db::demo(),
        dir: dir.path().to_owned(),
        input: "prueba".into(),
        ..Default::default()
    };
    app.submit("lock").unwrap();
    app.submit("unlock").unwrap();
    app.private_view
        .as_mut()
        .unwrap()
        .doc
        .text
        .push_str("SECRETO");
    app.private_edit.as_mut().unwrap().changed = Some(Instant::now());
    assert!(app.save());
    for f in ["biblioteca.json", "anterior.json"] {
        assert!(
            !fs::read_to_string(dir.path().join(f))
                .unwrap()
                .contains("SECRETO")
        )
    }
    let mut n = app.db.notes[0].clone();
    n.protect("prueba").unwrap();
    assert!(n.doc.text.ends_with("SECRETO"));
}

#[test]
fn no_folder_cycles() {
    let mut d = Db::demo();
    assert!(d.reparent("Viajes", "Personal"));
    assert!(!d.reparent("Personal", "Viajes"));
    assert!(!d.reparent("Viajes", "Viajes"));
    assert!(d.reparent("Viajes", ""))
}

#[test]
fn spring_frames_and_accessibility() {
    let ctx = Context::default();
    let sample = |time, on| {
        let mut v = 0.;
        let _ = ctx.run(
            RawInput {
                time: Some(time),
                ..Default::default()
            },
            |ctx| v = spring(ctx, Id::new("spring"), on, 1.),
        );
        v
    };
    assert_eq!(sample(0., false), 0.);
    assert_eq!(sample(1., true), 0.);
    assert!((sample(1.25, true) - 0.72).abs() < 0.001);
    assert!((sample(1.25, false) - 0.72).abs() < 0.001);
    assert_eq!(sample(2.5, false), 0.);
    ctx.style_mut(|s| s.animation_time = 0.);
    assert_eq!(sample(2.6, true), 1.);
}

#[test]
fn task_hit_and_gap() {
    let ctx = Context::default();
    let mut app = sample(&ctx);
    let id = Id::new(("edit", &app.db.notes[0].id));
    for z in [1., 0.8, 1.5, 2.] {
        app.zoom = z;
        app.db.notes[0].doc = Doc::html("<h1>Título</h1><div><input>Comprar</div>");
        frame(&mut app, &ctx, vec![]);
        frame(&mut app, &ctx, vec![]);
        let row = app.rich.test_task();
        let x = row.glyphs[3].pos.x;
        assert!((x - 30. * z).abs() < 1.5, "gap {x} at {z}");
        let y = 84. + row.rect.center().y - 1. * z;
        let pos = pos2(499. + 9. * z, y);
        let out = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(1350., 800.))),
                events: vec![Event::PointerMoved(pos)],
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default()
                    .frame(Frame::NONE)
                    .show(ctx, |ui| app.panels(ui, palette(false)));
            },
        );
        assert_eq!(out.platform_output.cursor_icon, CursorIcon::PointingHand);
        click(&mut app, &ctx, pos.x, pos.y);
        assert!(app.db.notes[0].doc.text.contains("●  Comprar"));
        assert!(!ctx.memory(|m| m.has_focus(id)));
        assert!((app.rich.test_task().glyphs[3].pos.x - x).abs() < 1.);
        click(&mut app, &ctx, pos.x + 43. * z, pos.y);
        assert!(ctx.memory(|m| m.has_focus(id)));
        click(&mut app, &ctx, pos.x, pos.y);
        assert!(app.db.notes[0].doc.text.contains("○  Comprar"));
        assert!(!ctx.memory(|m| m.has_focus(id)));
    }
}

#[test]
fn complex_clipboard_content() {
    let s = r#"<style>.emph{font-weight:bold;color:rgb(120,12,240)}</style><!--StartFragment--><h1>Título</h1><blockquote><p class="emph">A <sup>2</sup></p></blockquote><ul><li>Uno<ul><li>Dos</li></ul></li></ul><table><tr><th rowspan="2">A</th><th colspan="2">B</th></tr><tr><td>C</td><td>D</td></tr></table><p>Fin</p><!--EndFragment-->"#;
    let d = html::clipboard_html(s);
    for style in ["b", "fg:780cf0", "sup", "quote", "indent:1"] {
        assert!(
            d.styles.iter().any(|(_, _, s)| s == style),
            "missing {style}"
        )
    }
    assert_eq!(d.tables[0][0], ["A", "B", ""]);
    assert_eq!(d.tables[0][1], ["", "C", "D"]);
    assert_eq!(Merge::at(&d.merges, 0, 0, 0), Some((2, 1)));
    assert_eq!(Merge::at(&d.merges, 0, 0, 2), None);
    assert!(d.export(true).contains("rowspan=") && d.export(true).contains("colspan="));
    let out = d.export(true);
    assert!(out.find("<table>").unwrap() < out.find("Fin").unwrap());
    assert!(out.contains("color:#780cf0"));
    assert!(out.contains("<blockquote>"));
    let raw = html::clipboard_html("<table><tr><td colspan='90'>Texto</td></tr></table>");
    assert!(raw.tables.is_empty());
}
#[test]
fn paste_embedded_images() {
    use base64::{Engine, engine::general_purpose::STANDARD};
    let data = image_png();
    let html = format!(
        "<p>inicio</p><img alt='mapa' src='data:image/png;base64,{}'><table><tr><td>lugar</td></tr></table><p>fin</p>",
        STANDARD.encode(&data)
    );
    let tmp = tempfile::tempdir().unwrap();
    let ctx = Context::default();
    let mut a = sample(&ctx);
    a.dir = tmp.path().into();
    fs::create_dir(a.dir.join("Adjuntos")).unwrap();
    a.db.notes[0].doc = Doc::default();
    assert!(a.paste_html(&html));
    let d = &a.db.notes[0].doc;
    assert_eq!(d.files.len(), 1);
    assert_eq!(
        fs::read(a.dir.join("Adjuntos").join(&d.files[0].0)).unwrap(),
        data
    );
    assert_eq!(d.blocks[1].1, "table-0");
    a.act("undo", &ctx);
    assert!(a.db.notes[0].doc == Doc::default());
    let private = html::clipboard_html(&html);
    assert!(private.files.is_empty() && private.text.contains("mapa"));
}
#[test]
fn formatting_menu_actions() {
    let ctx = Context::default();
    let mut a = sample(&ctx);
    a.db.notes[0].doc = Doc::html("áé\ntexto");
    a.cursor = [0, 2];
    for k in ["quote", "indent", "indent", "outdent"] {
        a.act(k, &ctx)
    }
    let d = &a.db.notes[0].doc;
    assert!(d.styles.contains(&(0, 4, "quote".into())));
    assert!(d.styles.contains(&(0, 4, "indent:1".into())));
    a.act("clear_format", &ctx);
    assert!(a.db.notes[0].doc.styles.is_empty());
    a.act("undo", &ctx);
    assert_eq!(a.db.notes[0].doc.styles.len(), 2);
}

#[test]
fn css_specificity_and_export() {
    let s = r#"<style>
.article {--accent:hsl(210 100% 50%);font-size:12pt}
.article > p[data-x] { color:var(--accent);letter-spacing:0.1em;text-align:right;font-size:125%;font-family:Georgia;line-height:1.6 }
#dest {font-style: italic !important}
.article .omit {display:none}
p {color: red}
</style><section class="article"><p data-x id="dest" style="font-style:normal">Café <span style="background-color:rgba(255,0,0,.5)">rojo</span><em class="omit">invisible</em></p></section>"#;
    let d = html::clipboard_html(s);
    assert_eq!(d.text, "Café rojo");
    for expected in [
        "fg:0080ff",
        "i",
        "line:32.00",
        "size:20.00",
        "face:serif",
        "align:right",
        "spacing:2.00",
        "bg:ff000080",
    ] {
        assert!(
            d.styles.iter().any(|(_, _, s)| s == expected),
            "missing {expected} in {:?}",
            d.styles
        );
    }
    let out = d.export(true);
    assert!(
        out.contains("text-align:right")
            && out.contains("font-size:20px")
            && out.contains("#ff000080")
    );
    assert!(!out.contains("invisible"));
}
#[test]
fn css_cascade_limits() {
    let s = r#"<style>.x {color:red!important} p.x { color: rgb(0,128,64) !important } p + p {white-space:pre-wrap} .x {--bad:var(--bad);background-color:var(--bad);}</style><p class="x" style="color:blue">ABC</p><p>X   Y</p>"#;
    let d = html::clipboard_html(s);
    assert_eq!(d.text, "ABC\nX   Y");
    assert!(d.styles.iter().any(|(_, _, s)| s == "fg:008040"));
    assert!(!d.export(true).contains("--bad"));
}

#[test]
fn css_shorthand_and_calculated_lengths() {
    let d = html::clipboard_html(
        "<style>p{font: italic 700 12pt/1.5 Georgia, serif;letter-spacing:calc(0.1em + 1px)}</style><p>Agua</p>",
    );
    for key in [
        "size:16.00",
        "line:24.00",
        "face:serif",
        "b",
        "i",
        "spacing:2.60",
    ] {
        assert!(d.styles.iter().any(|(_, _, s)| s == key), "{:?}", d.styles)
    }
    assert!(css::length("calc(1em / 0)", 15.).is_none());
}

#[test]
fn voice_controls() {
    let ctx = Context::default();
    let mut app = sample(&ctx);
    app.test = true;
    app.act("mic", &ctx);
    let original = app.db.notes[0].doc.clone();
    assert!(app.voice.active);
    for _ in 0..3 {
        frame(&mut app, &ctx, vec![])
    }
    click(&mut app, &ctx, 760., 473.);
    assert_eq!(app.dialog, "mic");
    click(&mut app, &ctx, 690., 473.);
    assert!(app.dialog.is_empty() && !app.voice.active);
    app.act("mic", &ctx);
    frame(&mut app, &ctx, vec![]);
    frame(
        &mut app,
        &ctx,
        vec![Event::Key {
            key: Key::Escape,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Default::default(),
        }],
    );
    assert!(app.dialog.is_empty() && !app.voice.active);
    assert!(app.db.notes[0].doc == original)
}

#[test]
fn legacy_smart_and_deleted() {
    let tmp = tempfile::tempdir().unwrap();
    let db = serde_json::json!({"folders":[{"id":"child","name":"Dentro","parent":"outer"},{"id":"outer","name":"Viajes"},{"id":"smart","name":"Search","smart":true,"rules":[{"type":"folder","value":"outer"},{"type":"text","value":"Café | té"},{"type":"created","value":"7"}]},{"id":"either","name":"O","smart":true,"any":true,"rules":[{"type":"tag","value":"otra"},{"type":"pin","value":""}]}],
 "notes":[{"id":"first","folder":"child","pin":true,"html":"Café | té"},{"id":"trash","deleted":true,"html":"Adiós"}]});
    fs::write(
        tmp.path().join("notas.json"),
        serde_json::to_vec(&db).unwrap(),
    )
    .unwrap();
    let mut a = App {
        dir: tmp.path().into(),
        ..Default::default()
    };
    a.import_legacy(tmp.path().into()).unwrap();
    for name in ["Search", "O"] {
        let f = a.db.folders.iter().find(|f| f.name == name).unwrap();
        assert!(a.db.matches(&a.db.notes[0], &f.id), "{}", f.rule);
        assert!(!a.db.matches(&a.db.notes[1], &f.id));
    }
    assert!(a.db.matches(&a.db.notes[1], "!"));
    assert!(a.import_legacy(tmp.path().into()).is_err());
    assert_eq!(a.db.folders.len(), 5);
}
#[test]
fn compressed_embedded_and_safe() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path().join("Adjuntos");
    fs::create_dir(&dir).unwrap();
    let wav = voice::sample();
    let flac = voice::compress(&wav).unwrap();
    assert!(flac.starts_with(b"fLaC") && flac.len() < wav.len());
    let mut d = Doc::html("<p>Primero</p><p>Segundo</p>");
    let k = id();
    fs::write(dir.join(&k), flac).unwrap();
    d.anchor(0, k.clone());
    d.files.push((k, "prueba.flac".into()));
    let other = id();
    fs::write(dir.join(&other), b"xyz").unwrap();
    d.files.push((other, "x\\\" onclick=\\\"test.bin".into()));
    let html = d.embedded(tmp.path()).unwrap();
    assert!(html.contains("data:audio/flac;base64,"));
    assert!(html.find("<audio").unwrap() < html.find("Segundo").unwrap());
    assert!(!html.contains("\" onclick=\""));
    d.files.push(("../xx".into(), "mala.jpg".into()));
    assert!(d.embedded(tmp.path()).is_err());
}
#[test]
fn text_transform_inherits() {
    let d = html::clipboard_html(
        "<div style='text-transform:uppercase;white-space:pre-line'>café   con\n<b>leche</b></div>",
    );
    assert_eq!(d.text, "CAFÉ CON\nLECHE");
}

#[test]
fn lossless_synthetic_roundtrip() {
    let wav = voice::sample();
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("prueba.flac");
    fs::write(&path, voice::compress(&wav).unwrap()).unwrap();
    assert_eq!(
        claxon::FlacReader::open(&path)
            .unwrap()
            .streaminfo()
            .samples,
        Some(44100)
    );
    let decoded = voice::pcm(&path).unwrap();
    let original = hound::WavReader::new(std::io::Cursor::new(wav)).unwrap();
    let roundtrip = hound::WavReader::open(decoded.path()).unwrap();
    assert_eq!(original.spec(), roundtrip.spec());
    assert!(
        original
            .into_samples::<i16>()
            .map(Result::unwrap)
            .eq(roundtrip.into_samples::<i16>().map(Result::unwrap))
    );
}

#[test]
fn editor_line_geometry_at_zoom_and_dpi() {
    for scale in [1., 1.25, 1.5, 2.] {
        let ctx = Context::default();
        setup(&ctx);
        ctx.set_pixels_per_point(scale);
        let mut rich = rich::Rich::default();
        let doc = Doc::html(
            "<h1>Árbol</h1><h2>Una cabecera de varias líneas para probar el ajuste</h2><p>Texto normal</p><p><input>Comprar</p>",
        );
        for zoom in [0.8, 1., 1.5, 2.] {
            let _ = ctx.run(RawInput::default(), |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    let gal = rich.shape(ui, &doc.text, 225., &doc.styles, palette(false), zoom);
                    let ppp = ctx.pixels_per_point();
                    assert!(gal.rows.len() > 4);
                    for (i, row) in gal.rows.iter().enumerate() {
                        let Some(g) = row
                            .glyphs
                            .iter()
                            .max_by(|a, b| a.font_height.total_cmp(&b.font_height))
                        else {
                            continue;
                        };
                        assert!(
                            (row.height() - g.font_height * 0.91).abs() <= 1.1 / ppp,
                            "row {i} at {zoom}"
                        );
                        for y in [row.min_y(), row.max_y()] {
                            assert!((y * ppp - (y * ppp).round()).abs() < 0.001);
                        }
                        let baseline = g.pos.y - g.font_ascent + g.font_height * 0.57;
                        assert!((row.rect.center().y - baseline).abs() < 1. / ppp);
                        let mid = gal.cursor_from_pos(vec2(g.pos.x, baseline));
                        assert_eq!(mid.rcursor.row, i);
                        let caret = gal.pos_from_cursor(&mid);
                        assert_eq!(caret.y_range(), row.rect.y_range());
                    }
                });
            });
        }
    }
}

#[test]
fn empty_line_after_attachment_keeps_its_caret() {
    let ctx = Context::default();
    setup(&ctx);
    let mut doc = Doc::default();
    doc.text = "Uno\n\nDos".into();
    doc.blocks.push((3, "table-0".into()));
    doc.tables.push(vec![vec!["celda".into()]]);
    let mut rich = rich::Rich::default();
    rich.prepare(&doc, &Default::default(), 400., 1.);
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            let gal = rich.shape(ui, &doc.text, 400., &[], palette(false), 1.);
            assert_eq!(gal.rows.len(), 3);
            let (top, height) = rich.positions["table-0"];
            let empty = &gal.rows[1];
            assert!(empty.rect.center().y > top + height && empty.max_y() <= gal.rows[2].min_y());
            assert_eq!(
                gal.cursor_from_pos(empty.rect.center().to_vec2())
                    .ccursor
                    .index,
                4
            );
        });
    });
}

#[test]
fn caret_and_selection_colors() {
    assert_eq!(
        text_geometry::selection(false),
        Color32::from_rgb(120, 91, 24)
    );
    assert_eq!(
        text_geometry::selection(true),
        Color32::from_rgb(252, 228, 156)
    );
    let ctx = Context::default();
    let mut app = sample(&ctx);
    let id = Id::new(("edit", &app.db.notes[0].id));
    panels::select_range(&ctx, id, [24, 24]);
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.cursor, [24, 24]);
    panels::select_range(&ctx, id, [3, 178]);
    frame(&mut app, &ctx, vec![]);
    assert_eq!(app.cursor, [3, 178]);
}

#[test]
fn caret_geometry_matches_first_keystroke() {
    let ctx = Context::default();
    setup(&ctx);
    let mut rich = rich::Rich::default();
    let _ = ctx.run(RawInput::default(), |ctx| {
        CentralPanel::default().show(ctx, |ui| {
            for z in [0.8, 1., 1.5, 2.] {
                let blank = rich.shape(ui, "", 500., &[], palette(false), z);
                let first = rich.shape(ui, "Á", 500., &[], palette(false), z);
                let a = blank.pos_from_cursor(&blank.begin());
                let b = first.pos_from_cursor(&first.begin());
                assert!(
                    (a.top() - b.top()).abs() <= 1. && (a.bottom() - b.bottom()).abs() <= 1.,
                    "{a:?} {b:?}"
                );
            }
        });
    });
}

#[test]
fn virtual_rows_follow_large_scroll_jumps() {
    let ctx = Context::default();
    setup(&ctx);
    let mut rich = rich::Rich::default();
    let text = "Línea de prueba con acentos y símbolos · 123\n".repeat(9000);
    for y in [0., 31200., 153000., 520., 0.] {
        let _ = ctx.run(
            RawInput {
                screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(920., 620.))),
                ..Default::default()
            },
            |ctx| {
                CentralPanel::default().show(ctx, |ui| {
                    ScrollArea::vertical()
                        .vertical_scroll_offset(y)
                        .show(ui, |ui| {
                            let origin = ui.cursor().min.y;
                            let g = rich.shape(ui, &text, 800., &[], palette(false), 1.);
                            assert_eq!(g.rows.len(), 9001);
                            let range = rich::visible_rows(&g, ui.clip_rect(), origin, 0.);
                            assert!(!range.is_empty());
                            for i in range {
                                assert!(!g.rows[i].visuals.mesh.is_empty(), "no mesh at {i}");
                                assert_eq!(
                                    rich.row_chars[i],
                                    i * text.lines().next().unwrap().chars().count() + i
                                );
                            }
                            assert!(
                                g.rows.iter().filter(|r| !r.visuals.mesh.is_empty()).count() < 120
                            );
                            assert!(g.num_vertices < 24000);
                        });
                });
            },
        );
    }
}
#[test]
fn wheel_moves_real_editor_and_reverses() {
    let ctx = Context::default();
    let mut app = sample(&ctx);
    app.db.notes[0]
        .doc
        .text
        .push_str(&"\nOtra línea de prueba".repeat(900));
    app.wheel = Some(Default::default());
    let mut last = 0.;
    for delta in [-40., 40.] {
        let before = last;
        for i in 0..50 {
            let mut events = vec![Event::PointerMoved(pos2(800., 320.))];
            if i < 10 {
                events.push(Event::MouseWheel {
                    unit: MouseWheelUnit::Point,
                    delta: vec2(0., delta),
                    modifiers: Default::default(),
                })
            }
            frame(&mut app, &ctx, events);
            last = app.wheel.as_ref().unwrap().position;
        }
        assert!((last - before + delta * 10.).abs() < 2., "{last} {before}");
    }
}

#[test]
fn dark_acrylic_slider() {
    let ctx = Context::default();
    let mut a = sample(&ctx);
    a.dialog = "appearance".into();
    a.anchor = Some((pos2(1057., 32.), -1.));
    for _ in 0..4 {
        frame(&mut a, &ctx, vec![]);
    }
    click(&mut a, &ctx, 1220., 163.);
    assert!(a.db.dark_transparency.is_some_and(|v| v > 55));
    assert_eq!(a.dialog, "appearance");
    let stored: Db = serde_json::from_slice(&serde_json::to_vec(&a.db).unwrap()).unwrap();
    assert_eq!(stored.dark_transparency, a.db.dark_transparency);
    assert_eq!(
        palette(true).side,
        palette(true).with_transparency(true, Some(75)).side
    );
    for setting in [None, Some(DEFAULT_TRANSPARENCY)] {
        let p = palette(false).with_transparency(false, setting);
        assert_eq!(p.side.a(), 194);
        assert_eq!(p.glass.a(), 191);
    }
    assert_eq!(
        palette(false).with_transparency(false, Some(50)).side.a(),
        128
    );
    assert_eq!(
        palette(false).with_transparency(false, Some(0)).side.a(),
        255
    );
}
fn link_key(a: &mut App, c: &Context, key: Key) {
    frame(
        a,
        c,
        vec![Event::Key {
            key,
            physical_key: None,
            pressed: true,
            repeat: false,
            modifiers: Modifiers::NONE,
        }],
    );
}
#[test]
fn link_preserves_selection() {
    let c = Context::default();
    let mut a = sample(&c);
    a.cursor = [0, 5];
    let label: String = a.db.notes[0].doc.text.chars().take(5).collect();
    a.act("link", &c);
    frame(&mut a, &c, vec![]);
    frame(
        &mut a,
        &c,
        vec![Event::Paste("https://example.org/hola".into())],
    );
    link_key(&mut a, &c, Key::Enter);
    assert!(a.dialog.is_empty());
    let d = &a.db.notes[0].doc;
    assert!(d.text.starts_with(&label));
    assert!(
        d.styles
            .contains(&(0, label.len(), "url:https://example.org/hola".into()))
    );
}
#[test]
fn link_navigate_card() {
    let c = Context::default();
    let mut a = sample(&c);
    a.act("link", &c);
    a.input = "https://example.org/hola".into();
    frame(&mut a, &c, vec![]);
    for k in [Key::ArrowDown, Key::ArrowDown, Key::Enter] {
        link_key(&mut a, &c, k)
    }
    assert!(a.dialog.is_empty());
    assert!(
        a.db.notes[0]
            .doc
            .cards
            .iter()
            .any(|(_, u, _)| u == "https://example.org/hola")
    );
}
#[test]
fn link_cancel_and_internal() {
    let c = Context::default();
    let mut a = sample(&c);
    let original = a.db.notes[0].doc.clone();
    a.act("link", &c);
    a.input = "https://user:pass@example.org/hola".into();
    frame(&mut a, &c, vec![]);
    link_key(&mut a, &c, Key::Enter);
    assert_eq!(a.dialog, "link");
    link_key(&mut a, &c, Key::Escape);
    assert!(a.dialog.is_empty());
    assert!(original == a.db.notes[0].doc);
    a.act("link", &c);
    a.input = "shopping".into();
    frame(&mut a, &c, vec![]);
    link_key(&mut a, &c, Key::Enter);
    assert!(
        a.db.notes[0]
            .doc
            .styles
            .iter()
            .any(|(_, _, s)| s == &format!("note:{}", a.db.notes[1].id))
    );
}

#[test]
fn integrated_caption_clicks() {
    use windows_sys::Win32::UI::WindowsAndMessaging::{
        SC_CLOSE, SC_MAXIMIZE, SC_MINIMIZE, SC_RESTORE,
    };
    let c = Context::default();
    let mut app = sample(&c);
    app.db.side = false;
    c.style_mut(|s| s.animation_time = 0.);
    for (w, offset, max, command) in [
        (1350., 65., false, SC_MAXIMIZE),
        (1350., 65., true, SC_RESTORE),
        (540., 44., false, SC_MINIMIZE),
        (540., 23., false, SC_CLOSE),
    ] {
        let pos = pos2(offset, 30.);
        let mut result = None;
        for step in 0..5 {
            let mut events = vec![Event::PointerMoved(pos)];
            if step >= 3 {
                events.push(Event::PointerButton {
                    pos,
                    button: PointerButton::Primary,
                    pressed: step == 3,
                    modifiers: Modifiers::NONE,
                });
            }
            let _ = c.run(
                RawInput {
                    screen_rect: Some(Rect::from_min_size(Pos2::ZERO, vec2(w, 600.))),
                    events,
                    ..Default::default()
                },
                |ctx| {
                    app.caption.begin(ctx);
                    CentralPanel::default().frame(Frame::NONE).show(ctx, |ui| {
                        app.panels(ui, palette(false));
                        result = caption::Caption::buttons(ui, false, max);
                    });
                },
            );
        }
        assert_eq!(result, Some(command));
    }
}

#[test]
fn accent_picker_click_and_reset() {
    let ctx = Context::default();
    let mut a = sample(&ctx);
    a.db.light = true;
    a.dialog = "appearance".into();
    a.anchor = Some((pos2(1057., 32.), -1.));
    for _ in 0..4 {
        frame(&mut a, &ctx, vec![]);
    }
    click(&mut a, &ctx, 1190., 161.);
    assert_eq!(a.db.accent.as_deref(), Some("Blue"));
    assert_eq!(a.dialog, "appearance");
    click(&mut a, &ctx, 1065., 161.);
    assert_eq!(a.db.accent, None);
}
#[test]
fn accent_preferences() {
    let legacy: Db = serde_json::from_str("{}").unwrap();
    assert_eq!(accent_color(legacy.accent.as_deref(), false), GOLD);
    assert_eq!(accent_color(Some("unknown"), true), GOLD);
    for (name, _, _) in ACCENTS {
        let db = Db {
            accent: Some(name.into()),
            ..Default::default()
        };
        let stored: Db = serde_json::from_slice(&serde_json::to_vec(&db).unwrap()).unwrap();
        assert_eq!(stored.accent, db.accent);
        for light in [true, false] {
            let color = accent_color(stored.accent.as_deref(), light);
            assert_eq!(color == GOLD, name == "Gold");
            assert_eq!(color.a(), 255);
        }
    }
}
