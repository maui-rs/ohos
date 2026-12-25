fn main() {
    cfg_select! {
        target_os = "wasi" => {}
        _ => {
            #[cfg(target_family = "wasm")]
            maui_platform::web_init();
            ohos_example::configure(maui_platform::application())
                .with_quit_mode(maui::QuitMode::LastWindowClosed)
                .run(ohos_example::launch);
        }
    }
}
