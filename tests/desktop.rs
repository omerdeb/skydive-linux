//! Run only within a private Xvfb + dbus-run-session pair.
use gtk::prelude::*;
use serde_json::{json, Value};
use std::io::Write;
use std::process::{Command, Stdio};

fn query(spec: &Value, identity: Value) -> Option<Value> {
    let mut child = Command::new(env!("CARGO_BIN_EXE_skydive-linux"))
        .arg("--access-worker")
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .spawn()
        .unwrap();
    child
        .stdin
        .take()
        .unwrap()
        .write_all(json!([spec, identity]).to_string().as_bytes())
        .unwrap();
    let out = child.wait_with_output().unwrap();
    assert!(out.status.success());
    serde_json::from_slice(&out.stdout).ok()
}

#[test]
#[ignore = "requires a private graphical session"]
fn accessible_actions() {
    assert_eq!(std::env::var("SKYDIVE_ISOLATED").as_deref(), Ok("1"));
    glib::set_prgname(Some("SkydiveFixture"));
    glib::set_application_name("SkydiveFixture");
    gtk::init().unwrap();
    let w = gtk::Window::new(gtk::WindowType::Toplevel);
    let col = gtk::Box::new(gtk::Orientation::Vertical, 0);
    let b = gtk::Button::with_label("Deneme");
    let clicked = std::rc::Rc::new(std::cell::Cell::new(false));
    let flag = clicked.clone();
    b.connect_clicked(move |_| flag.set(true));
    let entry = gtk::Entry::new();
    gtk::atk::prelude::AtkObjectExt::set_name(&entry.accessible().unwrap(), "Başlık");
    let name = gtk::Label::with_mnemonic("_Başlık");
    name.set_mnemonic_widget(Some(&entry));
    col.add(&b);
    col.add(&name);
    col.add(&entry);
    w.add(&col);
    w.show_all();
    let observed = clicked.clone();
    let written = entry.clone();
    let worker = std::thread::spawn(|| {
        std::thread::sleep(std::time::Duration::from_millis(600));
        for spec in [
            json!(["SkydiveFixture", "Deneme", ""]),
            json!(["SkydiveFixture", "Başlık", "İyi günler"]),
        ] {
            let target = query(&spec, Value::Null).expect("named target");
            assert_eq!(query(&spec, json!(["stale"])), None);
            assert!(query(&spec, target).is_some());
        }
    });
    glib::timeout_add_local(std::time::Duration::from_millis(100), move || {
        if clicked.get() && entry.text() == "İyi günler" {
            gtk::main_quit();
            return glib::ControlFlow::Break;
        }
        glib::ControlFlow::Continue
    });
    glib::timeout_add_local_once(std::time::Duration::from_secs(5), gtk::main_quit);
    gtk::main();
    worker.join().unwrap();
    assert!(observed.get());
    assert_eq!(written.text(), "İyi günler");
}
