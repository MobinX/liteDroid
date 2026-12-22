use egui::{Align2, Area, Color32, Id, RichText};

/// Status line in the middle of the window while there is no Android surface
/// to show. Window controls come from the host decorations (WSLg/Weston);
/// decoration-close runs the same clean shutdown path.
pub fn overlay(ctx: &egui::Context, status: &str, has_client: bool) {
    if !has_client {
        Area::new(Id::new("wdroid-status"))
            .anchor(Align2::CENTER_CENTER, egui::vec2(0.0, 0.0))
            .show(ctx, |ui| {
                ui.label(RichText::new(status).size(15.0).color(Color32::from_gray(190)));
            });
    }
}

pub const SIDEBAR_WIDTH:i32=64;
pub const ROW_HEIGHT:i32=48;
pub const TOP:i32=10;
pub const LABELS:[&str;9]=["Power","Vol +","Vol -","Capture","Rotate","Back","Home","Recents","Max"];
pub fn sidebar(ctx:&egui::Context,width:f32) {
    let pos=egui::pos2(width-SIDEBAR_WIDTH as f32,0.0);
    egui::Area::new(egui::Id::new("wdroid-sidebar")).fixed_pos(pos)
        .order(egui::Order::Foreground).interactable(false).show(ctx,|ui| {
        let height=ctx.screen_rect().height();
        ui.set_min_size(egui::vec2(SIDEBAR_WIDTH as f32,height));
        let painter=ui.painter();
        painter.rect_filled(egui::Rect::from_min_size(pos,egui::vec2(SIDEBAR_WIDTH as f32,height)),0.0,Color32::from_rgb(32,36,42));
        for (i,label) in LABELS.iter().enumerate() {
            let y=TOP as f32+i as f32*ROW_HEIGHT as f32;
            if y+ROW_HEIGHT as f32>height {break;}
            let rect=egui::Rect::from_min_size(egui::pos2(pos.x+4.0,y),egui::vec2(56.0,42.0));
            painter.rect_filled(rect,6.0,Color32::from_rgb(48,54,62));
            painter.text(rect.center(),egui::Align2::CENTER_CENTER,*label,egui::FontId::proportional(12.0),Color32::from_rgb(220,230,238));
        }
    });
}
pub fn row_at(x:f64,y:f64,width:i32)->Option<usize>{
    if x<(width-SIDEBAR_WIDTH) as f64 || y<TOP as f64 {return None;}
    let row=((y-TOP as f64)/ROW_HEIGHT as f64) as usize;
    (row<LABELS.len()).then_some(row)
}
