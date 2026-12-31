// Copyright 2026 Tahsan Ahmed Rafat and contributors
// SPDX-License-Identifier: Apache-2.0

//! The few texts the app says without a page: the menu next to the clock and
//! its hint. All others are in `frontend/src/lang`.

use tauri::{AppHandle, Manager};

use crate::settings::SettingsStore;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Text {
    Open,
    CloseToTray,
    Quit,
    StillRunning,
    HowToQuit,
}

/// The text in the language of the app.
pub fn text(app: &AppHandle, text: Text) -> String {
    let code = app
        .try_state::<SettingsStore>()
        .map(|store| store.get().language)
        .unwrap_or_default();
    in_language(&code, text).replace("{app}", core_model::SHORT_NAME)
}

fn in_language(code: &str, text: Text) -> &'static str {
    let [open, tray, quit, running, how] = match code {
        "fr" => [
            "Ouvrir {app}",
            "Réduire dans la zone de notification",
            "Quitter",
            "Toujours actif en arrière-plan",
            "L’application est dans la zone de notification. Désactivez « Réduire dans la zone de notification » dans les paramètres pour la quitter en fermant la fenêtre.",
        ],
        "es" => [
            "Abrir {app}",
            "Cerrar en la bandeja",
            "Salir",
            "Sigue activa en segundo plano",
            "La aplicación está en el área de notificación. Desactiva «Cerrar en la bandeja» en Configuración para salir al cerrar la ventana.",
        ],
        "de" => [
            "{app} öffnen",
            "Beim Schließen in den Infobereich",
            "Beenden",
            "Läuft im Hintergrund weiter",
            "Die App ist im Infobereich. Schalte „Beim Schließen in den Infobereich“ in den Einstellungen aus, um sie mit dem Fenster zu beenden.",
        ],
        "it" => [
            "Apri {app}",
            "Chiudi nell’area di notifica",
            "Esci",
            "Ancora attiva in background",
            "L’app è nell’area di notifica. Disattiva «Chiudi nell’area di notifica» nelle impostazioni per uscire quando chiudi la finestra.",
        ],
        "pt" => [
            "Abrir {app}",
            "Fechar para a bandeja",
            "Sair",
            "Ainda em execução em segundo plano",
            "O aplicativo está na área de notificação. Desative “Fechar para a bandeja” nas Configurações para sair ao fechar a janela.",
        ],
        "ja" => [
            "{app} を開く",
            "閉じるときに通知領域に残す",
            "終了",
            "バックグラウンドで実行中です",
            "アプリは通知領域にあります。ウィンドウを閉じたときに終了するには、設定で「閉じるときに通知領域に残す」をオフにしてください。",
        ],
        "ko" => [
            "{app} 열기",
            "닫을 때 트레이로 보내기",
            "종료",
            "백그라운드에서 계속 실행 중",
            "앱이 알림 영역에 있습니다. 창을 닫을 때 종료하려면 설정에서 ‘닫을 때 트레이로 보내기’를 끄세요.",
        ],
        "zh-CN" => [
            "打开 {app}",
            "关闭时最小化到托盘",
            "退出",
            "仍在后台运行",
            "应用位于通知区域。若要在关闭窗口时退出，请在“设置”中关闭“关闭时最小化到托盘”。",
        ],
        _ => [
            "Open {app}",
            "Close to tray",
            "Quit",
            "Still running in the background",
            "The app is in the notification area. Turn off Close to tray in Settings to quit when you close the window.",
        ],
    };
    match text {
        Text::Open => open,
        Text::CloseToTray => tray,
        Text::Quit => quit,
        Text::StillRunning => running,
        Text::HowToQuit => how,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_language_of_the_app_has_its_texts() {
        for code in crate::settings::LANGUAGES {
            let own = *code != "en";
            for text in [Text::Quit, Text::StillRunning, Text::HowToQuit] {
                assert_eq!(in_language(code, text) != in_language("en", text), own);
            }
            assert!(in_language(code, Text::Open).contains("{app}"));
        }
    }
}
