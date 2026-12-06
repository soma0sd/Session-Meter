# Microsoft Store 등록 정보

## 한국어

- 제품명 · 세션미터
- 분류 · 유틸리티 및 도구
- 설명 · 세션미터는 Claude, Codex, Gemini, Antigravity IDE의 구독 한도와 초기화 시각을 Windows 트레이, 데스크톱 위젯, 통계 창에서 표시합니다. 위젯은 서비스별로 표시하거나 하나의 창에 모아 배치할 수 있습니다. 통계에서 사용 이력을 조회하고, 정해 둔 사용률에 도달하면 Windows 알림을 받을 수 있습니다.
- 연결 · Claude, Codex, Gemini 조회에는 해당 서비스 계정 연결이 필요합니다. Antigravity 조회에는 로컬 IDE 또는 agy CLI가 필요합니다. 서비스 사업자가 제공하는 공식 앱이나 공식 연동은 아닙니다.
- 새로운 기능 · 컴팩트 위젯과 막대형·원형 도킹 배치에 서비스 아이콘을 표시합니다. 일시적 오류로 로그인이 풀리던 문제를 수정했으며, 세션은 약 6시간마다 그리고 Windows 절전 복귀 후 자동으로 갱신됩니다. 다른 서비스에 로그인한 상태에서 Claude에서 로그아웃하면 Claude 위젯이 숨겨집니다.

## English

- Product name · SessionMeter
- Category · Utilities & tools
- Description · SessionMeter displays subscription quotas and reset times for Claude, Codex, Gemini, and Antigravity IDE. Open a widget for each service or arrange multiple services in one desktop window. The statistics window shows usage history, and Windows notifications alert you at selected usage thresholds.
- Connections · Connect your own Claude, Codex, or Gemini account to view its quota. Antigravity monitoring uses the local IDE or the installed agy CLI. This is an independent app and uses unofficial service integrations.
- Release notes · Compact widgets and docked bar and ring layouts now show service icons. Temporary errors no longer sign you out, and sessions refresh automatically about every six hours and after Windows resumes from sleep. The Claude widget hides after sign-out if another service is still signed in.

## 日本語

- Product name: SessionMeter
- Description: Claude、Codex、Gemini、Antigravity IDE のサブスクリプション使用枠とリセット時刻を、Windows のタスクトレイ、デスクトップウィジェット、統計ウィンドウで確認できます。ウィジェットを1つのウィンドウにまとめ、使用履歴を確認し、設定した使用率に達すると通知を受け取れます。Claude、Codex、Gemini には各サービスへのログインが必要です。Antigravity はローカルの IDE または agy CLI を使用します。SessionMeter は非公式の連携を使用する独立したアプリです。
- Release notes: コンパクトウィジェットとドックのバー型・リング型にサービスのアイコンを表示します。一時的なエラーでログアウトする問題を修正し、約6時間ごとと Windows のスリープ復帰後にセッションを自動更新します。他のサービスにログインしている状態で Claude からログアウトすると、Claude ウィジェットが非表示になります。

## 简体中文

- Product name: SessionMeter
- Description: 在 Windows 系统托盘、桌面小组件和统计窗口中查看 Claude、Codex、Gemini 和 Antigravity IDE 的订阅配额及重置时间。可以将小组件合并到同一窗口、查看用量历史，并在达到设定的使用比例时收到通知。Claude、Codex 和 Gemini 需要登录各自的服务。Antigravity 使用本地 IDE 或 agy CLI。SessionMeter 是一款使用非官方集成的独立应用。
- Release notes: 紧凑小组件以及条形和环形停靠布局现在显示服务图标。修复了临时错误导致退出登录的问题，登录会话约每 6 小时及 Windows 从睡眠状态恢复后自动刷新。如果其他服务仍处于登录状态，退出 Claude 后会隐藏 Claude 小组件。

## Deutsch

- Product name: SessionMeter
- Description: Zeige Abonnementkontingente und Zurücksetzungszeiten für Claude, Codex, Gemini und Antigravity IDE im Windows-Infobereich, in Desktop-Widgets und in der Statistik an. Gruppiere Widgets in einem Fenster, sieh dir den Nutzungsverlauf an und lass dich bei festgelegten Grenzwerten benachrichtigen. Für Claude, Codex und Gemini ist eine Anmeldung beim jeweiligen Dienst nötig. Antigravity verwendet die lokale IDE oder die agy-CLI. SessionMeter ist eine unabhängige App mit inoffiziellen Integrationen.
- Release notes: Kompakte Widgets sowie angedockte Balken- und Ringlayouts zeigen Dienstsymbole. Vorübergehende Fehler führen nicht mehr zur Abmeldung, und Sitzungen werden etwa alle sechs Stunden sowie nach dem Aufwachen von Windows automatisch aktualisiert. Das Claude-Widget wird nach der Abmeldung ausgeblendet, wenn ein anderer Dienst noch angemeldet ist.

## Español

- Product name: SessionMeter
- Description: Consulta las cuotas de suscripción y los horarios de restablecimiento de Claude, Codex, Gemini y Antigravity IDE en la bandeja de Windows, los widgets del escritorio y la ventana de estadísticas. Agrupa los widgets en una ventana, revisa el historial de uso y recibe avisos al alcanzar los umbrales configurados. Claude, Codex y Gemini requieren iniciar sesión en el servicio correspondiente. Antigravity usa el IDE local o la CLI agy. SessionMeter es una aplicación independiente con integraciones no oficiales.
- Release notes: Los widgets compactos y los diseños acoplados de barras y anillos muestran iconos de servicio. Los errores temporales ya no cierran las sesiones, que se actualizan automáticamente cada seis horas aproximadamente y cuando Windows sale de la suspensión. Al cerrar sesión en Claude, su widget se oculta si sigue abierta la sesión de otro servicio.

## 공통 정보

- 개인정보 처리방침 · https://soma0sd.github.io/Session-Meter/privacy.html
- 지원 · https://github.com/soma0sd/Session-Meter/issues
- 가격 · 무료
- 인증 참고 · 전통적인 Win32/Tauri 데스크톱 앱으로 트레이, 독립 창, 앱 데이터 및 WebView2 사용을 위해 `runFullTrust`가 필요합니다. Windows 시작 앱 등록은 사용자가 설정에서 선택합니다. 서비스 사용량은 연결한 계정 또는 로컬 Antigravity에서 조회하며 로그인 전에는 조회할 수 없습니다. Microsoft Store에서 앱을 업데이트합니다.
