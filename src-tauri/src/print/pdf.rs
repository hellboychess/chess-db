//! HTML -> PDF. Windows : une fenêtre WebView2 cachée charge le HTML, puis
//! `ICoreWebView2_7::PrintToPdf` écrit le PDF sans boîte d'impression (R1.1-007).
//! Autres systèmes : impression indisponible.

use tauri::AppHandle;

/// Écrit le PDF du document `html` dans `path`. À appeler hors du fil de l'interface
/// (fil bloquant) : la fonction attend la fenêtre cachée, que le fil principal anime.
pub fn html_to_pdf(app: &AppHandle, html: &str, path: &str) -> Result<(), String> {
    #[cfg(windows)]
    {
        win::run(app, html, path)
    }
    #[cfg(not(windows))]
    {
        let _ = (app, html, path);
        Err(crate::msg!("backend.cmd.printNotAvailable").to_owned())
    }
}

#[cfg(windows)]
mod win {
    use std::sync::mpsc::{Sender, channel};
    use std::time::Duration;

    use ::windows::core::{HSTRING, Interface, PCWSTR};
    use tauri::webview::{PageLoadEvent, PlatformWebview};
    use tauri::{AppHandle, WebviewUrl, WebviewWindowBuilder};
    use webview2_com::Microsoft::Web::WebView2::Win32::{ICoreWebView2Environment6, ICoreWebView2_7};
    use webview2_com::PrintToPdfCompletedHandler;

    const LOAD_TIMEOUT: Duration = Duration::from_secs(120);
    const PRINT_TIMEOUT: Duration = Duration::from_secs(300);

    /// Supprime le HTML temporaire et ferme la fenêtre cachée, quoi qu'il arrive.
    struct Cleanup {
        html: String,
        window: Option<tauri::WebviewWindow>,
    }
    impl Drop for Cleanup {
        fn drop(&mut self) {
            if let Some(w) = self.window.take() {
                let _ = w.destroy();
            }
            let _ = std::fs::remove_file(&self.html);
        }
    }

    pub fn run(app: &AppHandle, html: &str, path: &str) -> Result<(), String> {
        // Le HTML (polices en base64, plusieurs Mo) dépasse la limite de NavigateToString (~2 Mo) :
        // toujours un fichier voisin du PDF, chargé par son URL.
        let path = std::path::absolute(path).map_err(|e| e.to_string())?.to_string_lossy().into_owned();
        let path = path.as_str();
        let html_path = format!("{path}.html");
        std::fs::write(&html_path, html).map_err(|e| e.to_string())?;
        let mut cleanup = Cleanup { html: html_path.clone(), window: None };
        let url = tauri::Url::from_file_path(&html_path).map_err(|_| format!("bad path {html_path}"))?;

        let (loaded_tx, loaded_rx) = channel::<()>();
        // Étiquette unique : la fermeture d'une fenêtre est asynchrone, l'étiquette précédente peut vivre encore.
        static N: std::sync::atomic::AtomicU32 = std::sync::atomic::AtomicU32::new(0);
        let label = format!("print-pdf-{}", N.fetch_add(1, std::sync::atomic::Ordering::Relaxed));
        let window = WebviewWindowBuilder::new(app, label, WebviewUrl::External(url))
            .visible(false)
            .inner_size(794.0, 1123.0)
            .on_page_load(move |_, p| {
                if matches!(p.event(), PageLoadEvent::Finished) {
                    let _ = loaded_tx.send(());
                }
            })
            .build()
            .map_err(|e| e.to_string())?;
        cleanup.window = Some(window.clone());
        loaded_rx.recv_timeout(LOAD_TIMEOUT).map_err(|e| format!("page load: {e}"))?;

        let (done_tx, done_rx) = channel::<Result<(), String>>();
        let out = path.to_owned();
        let tx = done_tx.clone();
        window
            .with_webview(move |pw| {
                if let Err(e) = unsafe { start_print(pw, &out, done_tx) } {
                    let _ = tx.send(Err(e.message()));
                }
            })
            .map_err(|e| e.to_string())?;
        done_rx.recv_timeout(PRINT_TIMEOUT).map_err(|e| format!("PrintToPdf: {e}"))?
    }

    /// Sur le fil de l'interface : réglages A4, marges 0 (le CSS les fixe), fonds imprimés, sans en-tête
    /// ni pied du navigateur ; lance PrintToPdf, dont le gestionnaire répond par `tx`.
    unsafe fn start_print(pw: PlatformWebview, out: &str, tx: Sender<Result<(), String>>) -> ::windows::core::Result<()> {
        unsafe {
            let core = pw.controller().CoreWebView2()?;
            let wv: ICoreWebView2_7 = core.cast()?;
            let env: ICoreWebView2Environment6 = pw.environment().cast()?;
            let s = env.CreatePrintSettings()?;
            s.SetPageWidth(8.27)?;
            s.SetPageHeight(11.69)?;
            s.SetMarginTop(0.0)?;
            s.SetMarginBottom(0.0)?;
            s.SetMarginLeft(0.0)?;
            s.SetMarginRight(0.0)?;
            s.SetShouldPrintBackgrounds(true)?;
            s.SetShouldPrintHeaderAndFooter(false)?;
            let handler = PrintToPdfCompletedHandler::create(Box::new(move |res: ::windows::core::Result<()>, ok: bool| {
                let _ = tx.send(match res {
                    Err(e) => Err(e.message()),
                    Ok(()) if ok => Ok(()),
                    Ok(()) => Err("PrintToPdf unsuccessful".to_owned()),
                });
                Ok(())
            }));
            let file = HSTRING::from(out);
            wv.PrintToPdf(PCWSTR(file.as_ptr()), &s, &handler)
        }
    }
}
