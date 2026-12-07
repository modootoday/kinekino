//! 작품 탐색 on the headless raster: empty row slots take no space, filled rows do.
use kinekino_player_ui::{Session, View, meari_props};
use meari_native::application::Renderer;

#[test]
fn empty_browse_slots_are_not_drawn() {
    let view = View {
        browsing: true,
        browse_heading: "작품 탐색".into(),
        browse_rows: vec!["com.example.fixture".into()],
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&view).unwrap();
    doc.update_module_props(meari_props(&view)).unwrap();
    let viewport = doc.viewport.clone();
    doc.renderer.rasterize(&viewport).unwrap();
    let base = &*doc.renderer.document;
    let height = |sel: &str| {
        let id = base.query_selector(sel).unwrap().unwrap();
        base.get_node(id).unwrap().final_layout().size.height
    };
    assert!(height("#br0") > 0.0);
    assert_eq!(height("#br1"), 0.0);
    assert_eq!(height("#browseMore"), 0.0);
    assert_eq!(height("#start"), 0.0);
    assert_eq!(
        height(".kk-browse-search"),
        0.0,
        "no search over the source list"
    );
}

#[test]
fn leaving_browse_for_an_episode_needs_a_remount() {
    let mut view = View {
        browsing: true,
        browse_heading: "Fake airing 01".into(),
        browse_rows: vec!["Fake airing 01 1화".into(), "Fake airing 01 2화".into()],
        ..View::default()
    };
    let (session, _) = Session::mount(&view).unwrap();
    view.browsing = false;
    view.has_media = true;
    view.playing = true;
    view.title = "Fake airing 01 2화".into();
    view.work = "Fake airing 01".into();
    view.playlist = vec![
        kinekino_player_ui::PlaylistItem {
            number: "01".into(),
            title: "Fake airing 01 1화".into(),
        },
        kinekino_player_ui::PlaylistItem {
            number: "02".into(),
            title: "Fake airing 01 2화".into(),
        },
    ];
    view.current = Some(1);
    assert!(!session.fits(&view));
    let (session, mut doc) = Session::mount(&view).unwrap();
    assert!(session.fits(&view));
    let viewport = doc.viewport.clone();
    doc.renderer.rasterize(&viewport).unwrap();
}

#[test]
fn the_search_row_is_drawn_inside_a_source() {
    let view = View {
        browsing: true,
        browse_heading: "com.example.fixture".into(),
        browse_rows: vec!["Work 0".into()],
        browse_search: true,
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&view).unwrap();
    doc.update_module_props(meari_props(&view)).unwrap();
    let viewport = doc.viewport.clone();
    doc.renderer.rasterize(&viewport).unwrap();
    let base = &*doc.renderer.document;
    let size = |sel: &str| {
        let id = base.query_selector(sel).unwrap().unwrap();
        base.get_node(id).unwrap().final_layout().size
    };
    let field = size("#browseQuery");
    assert!(field.height > 0.0 && field.width > 100.0);
    assert!(size("#browseSearch").height > 0.0);
}

#[test]
fn grid_layout_puts_rows_side_by_side() {
    let view = View {
        browsing: true,
        browse_heading: "com.example.fixture".into(),
        browse_rows: vec!["Work 0".into(), "Work 1".into()],
        browse_grid: true,
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&view).unwrap();
    doc.update_module_props(meari_props(&view)).unwrap();
    let viewport = doc.viewport.clone();
    doc.renderer.rasterize(&viewport).unwrap();
    let base = &*doc.renderer.document;
    let at = |sel: &str| {
        let id = base.query_selector(sel).unwrap().unwrap();
        base.get_node(id).unwrap().final_layout()
    };
    let (a, b) = (at("#br0"), at("#br1"));
    assert_eq!(a.location.y, b.location.y, "same grid row");
    assert!(b.location.x > a.location.x + a.size.width - 1.0);
    assert!(a.size.height > 40.0, "tiles are taller than list rows");
}

#[test]
fn browse_sources_empty_and_error_hide_layout_and_show_recovery_actions() {
    let hidden = |doc: &meari_native::infrastructure::document::InteractiveDocument, sel: &str| {
        let base = &*doc.renderer.document;
        let id = base.query_selector(sel).unwrap().unwrap();
        base.get_node(id)
            .unwrap()
            .attr(blitz_dom::local_name!("hidden"))
            .is_some()
    };
    let sources = View {
        browsing: true,
        browse_heading: "작품 탐색".into(),
        browse_rows: vec!["샘플 소스 A".into()],
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&sources).unwrap();
    let viewport = doc.viewport.clone();
    doc.update_module_props(meari_props(&sources)).unwrap();
    doc.renderer.rasterize(&viewport).unwrap();
    assert!(hidden(&doc, "#browseLayout"), "sources hides layout toggle");
    assert!(
        hidden(&doc, "#browseActions"),
        "sources hides recovery actions"
    );

    let empty = View {
        browsing: true,
        browse_heading: "작품 탐색".into(),
        browse_status: "표시할 항목이 없습니다.".into(),
        browse_mood: "idle",
        ..View::default()
    };
    doc.update_module_props(meari_props(&empty)).unwrap();
    doc.renderer.rasterize(&viewport).unwrap();
    assert!(hidden(&doc, "#browseLayout"));
    assert!(hidden(&doc, "#browseLists"));
    assert!(!hidden(&doc, "#browseActions"));
    assert!(!hidden(&doc, "#browseOpenFile"));
    assert!(hidden(&doc, "#browseRetry"));

    let error = View {
        browsing: true,
        browse_heading: "샘플 소스 B".into(),
        browse_search: true,
        browse_status: "연결 실패".into(),
        browse_mood: "error",
        ..View::default()
    };
    doc.update_module_props(meari_props(&error)).unwrap();
    doc.renderer.rasterize(&viewport).unwrap();
    assert!(hidden(&doc, "#browseLayout"));
    assert!(hidden(&doc, "#browseLists"));
    assert!(!hidden(&doc, "#browseActions"));
    assert!(!hidden(&doc, "#browseRetry"));
    assert!(!hidden(&doc, "#browseToSources"));
    assert!(hidden(&doc, "#browseOpenFile"));
}

#[test]
fn browse_sources_list_container_insets_rows_for_focus_outline() {
    let sources = View {
        browsing: true,
        browse_heading: "작품 탐색".into(),
        browse_rows: vec!["샘플 소스 A".into(), "샘플 소스 B".into()],
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&sources).unwrap();
    let viewport = doc.viewport.clone();
    doc.update_module_props(meari_props(&sources)).unwrap();
    doc.renderer.rasterize(&viewport).unwrap();
    let base = &*doc.renderer.document;
    let lists_id = base.query_selector("#browseLists").unwrap().unwrap();
    let rows_id = base.query_selector("#browseRows").unwrap().unwrap();
    let br0_id = base.query_selector("#br0").unwrap().unwrap();
    let lists_layout = base.get_node(lists_id).unwrap().final_layout();
    let rows_layout = base.get_node(rows_id).unwrap().final_layout();
    let br0_layout = base.get_node(br0_id).unwrap().final_layout();
    let left_inset = rows_layout.location.x + br0_layout.location.x;
    let top_inset = rows_layout.location.y + br0_layout.location.y;
    let right_inset = lists_layout.size.width - (left_inset + br0_layout.size.width);
    assert!(
        left_inset >= 2.0 && top_inset >= 2.0 && right_inset >= 2.0,
        "#br0 must have >=2px inset inside #browseLists (left={left_inset}, top={top_inset}, right={right_inset}) so 4-sided focus outline is not clipped"
    );
}

#[test]
fn grid_mode_uploads_thumbnail_raster_and_list_mode_hides_it() {
    use blitz_dom::node::{ImageData, SpecialElementData};
    use kinekino_core::source::ThumbnailImage;
    use kinekino_player_ui::VideoTexture;
    let mut view = View {
        browsing: true,
        browse_heading: "com.example.fixture".into(),
        browse_rows: vec!["Work 0".into(), "Work 1".into()],
        browse_grid: true,
        browse_thumbs: vec![
            Some(ThumbnailImage {
                width: 2,
                height: 2,
                rgba: vec![255; 16],
            }),
            None,
        ],
        browse_thumb_rev: 1,
        ..View::default()
    };
    let (_, mut doc) = Session::mount(&view).unwrap();
    doc.update_module_props(meari_props(&view)).unwrap();
    let mut tex = VideoTexture::default();
    assert!(tex.sync_studio(&mut doc, &view).unwrap());
    let base = &*doc.renderer.document;
    let thumb0 = base.query_selector("#brThumb0").unwrap().unwrap();
    let node0 = base.get_node(thumb0).unwrap();
    assert!(node0.attr(blitz_dom::local_name!("hidden")).is_none());
    assert!(matches!(
        node0.element_data().unwrap().special_data,
        SpecialElementData::Image(ref img) if matches!(**img, ImageData::Raster(ref r) if r.width == 2 && r.height == 2)
    ));
    let thumb1 = base.query_selector("#brThumb1").unwrap().unwrap();
    assert!(
        base.get_node(thumb1)
            .unwrap()
            .attr(blitz_dom::local_name!("hidden"))
            .is_some()
    );
    // Switching to list mode hides thumbnail slot.
    view.browse_grid = false;
    doc.update_module_props(meari_props(&view)).unwrap();
    let base = &*doc.renderer.document;
    let thumb0 = base.query_selector("#brThumb0").unwrap().unwrap();
    assert!(
        base.get_node(thumb0)
            .unwrap()
            .attr(blitz_dom::local_name!("hidden"))
            .is_some()
    );
}

#[test]
fn mount_with_viewport_sets_custom_dimensions() {
    let view = View::default();
    let (_, doc) = Session::mount_with_viewport(
        &view,
        None,
        meari_native::domain::Viewport {
            width: 960,
            height: 540,
            dark: true,
        },
    )
    .unwrap();
    assert_eq!((doc.viewport.width, doc.viewport.height), (960, 540));
}
