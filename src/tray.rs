#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum TrayAction {
    Show,
    Quit,
}

#[cfg(target_os = "linux")]
pub fn start_tray(tx: std::sync::mpsc::Sender<TrayAction>) {
    use std::collections::HashMap;
    use zbus::zvariant::{ObjectPath, OwnedValue, Value};

    struct SniService {
        tx: std::sync::mpsc::Sender<TrayAction>,
        pixmap: Vec<(i32, i32, Vec<u8>)>,
    }

    #[zbus::interface(name = "org.kde.StatusNotifierItem")]
    impl SniService {
        #[zbus(property)]
        fn category(&self) -> &str {
            "ApplicationStatus"
        }

        #[zbus(property)]
        fn id(&self) -> &str {
            "com.hotaro26.rustytube"
        }

        #[zbus(property)]
        fn title(&self) -> &str {
            "RustyTube"
        }

        #[zbus(property)]
        fn status(&self) -> &str {
            "Active"
        }

        #[zbus(property)]
        fn icon_name(&self) -> &str {
            "com.hotaro26.rustytube"
        }

        #[zbus(property)]
        fn icon_pixmap(&self) -> Vec<(i32, i32, Vec<u8>)> {
            self.pixmap.clone()
        }

        #[zbus(property)]
        fn item_is_menu(&self) -> bool {
            false
        }

        #[zbus(property)]
        fn menu(&self) -> ObjectPath<'_> {
            ObjectPath::from_static_str_unchecked("/MenuBar")
        }

        fn activate(&self, _x: i32, _y: i32) {
            let _ = self.tx.send(TrayAction::Show);
        }

        fn secondary_activate(&self, _x: i32, _y: i32) {
            let _ = self.tx.send(TrayAction::Show);
        }

        fn context_menu(&self, _x: i32, _y: i32) {}
    }

    struct DbusMenuService {
        tx: std::sync::mpsc::Sender<TrayAction>,
    }

    fn menu_item_value(id: i32, label: &str) -> OwnedValue {
        let mut props: HashMap<String, OwnedValue> = HashMap::new();
        if let Ok(v) = Value::from(label).try_to_owned() {
            props.insert("label".to_string(), v);
        }
        if let Ok(v) = Value::from(true).try_to_owned() {
            props.insert("enabled".to_string(), v.clone());
            props.insert("visible".to_string(), v);
        }
        let children: Vec<OwnedValue> = Vec::new();
        Value::from((id, props, children))
            .try_to_owned()
            .unwrap_or_else(|_| Value::from(0i32).try_into().unwrap())
    }

    #[zbus::interface(name = "com.canonical.dbusmenu")]
    impl DbusMenuService {
        #[zbus(property)]
        fn version(&self) -> u32 {
            3
        }

        #[zbus(property)]
        fn status(&self) -> &str {
            "normal"
        }

        fn get_layout(
            &self,
            parent_id: i32,
            _recursion_depth: i32,
            _property_names: Vec<String>,
        ) -> (u32, (i32, HashMap<String, OwnedValue>, Vec<OwnedValue>)) {
            if parent_id != 0 {
                return (1, (parent_id, HashMap::new(), Vec::new()));
            }
            let mut root_props: HashMap<String, OwnedValue> = HashMap::new();
            if let Ok(v) = Value::from("submenu").try_to_owned() {
                root_props.insert("children-display".to_string(), v);
            }
            let children = vec![
                menu_item_value(1, "Show RustyTube"),
                menu_item_value(2, "Quit RustyTube"),
            ];
            (1, (0, root_props, children))
        }

        fn about_to_show(&self, _id: i32) -> bool {
            false
        }

        fn event(&self, id: i32, event_id: &str, _data: OwnedValue, _timestamp: u32) {
            if event_id == "clicked" {
                match id {
                    1 => {
                        let _ = self.tx.send(TrayAction::Show);
                    }
                    2 => {
                        let _ = self.tx.send(TrayAction::Quit);
                    }
                    _ => {}
                }
            }
        }
    }

    fn decode_argb32_pixmap() -> Vec<(i32, i32, Vec<u8>)> {
        let bytes = include_bytes!("../assets/rustytube-128.png");
        let Ok(img) = image::load_from_memory(bytes) else {
            return Vec::new();
        };
        let rgba = img.to_rgba8();
        let w = rgba.width() as i32;
        let h = rgba.height() as i32;
        let mut argb = Vec::with_capacity((w * h * 4) as usize);
        for px in rgba.pixels() {
            argb.push(px[3]);
            argb.push(px[0]);
            argb.push(px[1]);
            argb.push(px[2]);
        }
        vec![(w, h, argb)]
    }

    let _ = std::thread::Builder::new()
        .name("rustytube-tray".to_string())
        .spawn(move || {
            let Ok(rt) = tokio::runtime::Builder::new_current_thread()
                .enable_all()
                .build()
            else {
                return;
            };
            rt.block_on(async move {
                let bus_name = format!("org.kde.StatusNotifierItem-{}-1", std::process::id());
                let sni = SniService {
                    tx: tx.clone(),
                    pixmap: decode_argb32_pixmap(),
                };
                let menu = DbusMenuService { tx };
                let Ok(conn) = zbus::connection::Builder::session()
                    .and_then(|b| b.name(bus_name.as_str()))
                    .and_then(|b| b.serve_at("/StatusNotifierItem", sni))
                    .and_then(|b| b.serve_at("/MenuBar", menu))
                else {
                    return;
                };
                let Ok(conn) = conn.build().await else {
                    return;
                };
                let _ = conn
                    .call_method(
                        Some("org.kde.StatusNotifierWatcher"),
                        "/StatusNotifierWatcher",
                        Some("org.kde.StatusNotifierWatcher"),
                        "RegisterStatusNotifierItem",
                        &(bus_name.as_str(),),
                    )
                    .await;
                std::future::pending::<()>().await;
            });
        });
}

#[cfg(not(target_os = "linux"))]
pub fn start_tray(_tx: std::sync::mpsc::Sender<TrayAction>) {}
