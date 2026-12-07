# Microsoft Store 등록 정보

## 한국어

- 제품명 · 세션미터
- 분류 · 유틸리티 및 도구
- 설명 · 세션미터는 Claude, Codex, Gemini, Antigravity IDE의 구독 한도와 초기화 시각을 Windows 트레이, 데스크톱 위젯, 통계 창에서 표시합니다. 위젯은 서비스별로 표시하거나 하나의 창에 모아 배치할 수 있습니다. 통계에서 사용 이력을 조회하고, 정해 둔 사용률에 도달하면 Windows 알림을 받을 수 있습니다.
- 연결 · Claude, Codex, Gemini 조회에는 해당 서비스 계정 연결이 필요합니다. Antigravity 조회에는 로컬 IDE 또는 agy CLI가 필요합니다. 서비스 사업자가 제공하는 공식 앱이나 공식 연동은 아닙니다.
- 새로운 기능 · 개별 위젯과 도킹 창의 크기를 80~150%로 조절할 수 있으며 글자, 아이콘, 그래프, 메뉴가 같은 비율로 바뀝니다. 도킹 배치에 스파크라인을 추가했고, 위젯 스타일 창의 카드 크기와 정렬을 정리했습니다. Claude 로그인에서 Google 창이 열리지 않던 문제를 수정했습니다.

## English

- Product name · SessionMeter
- Category · Utilities & tools
- Description · SessionMeter displays subscription quotas and reset times for Claude, Codex, Gemini, and Antigravity IDE. Open a widget for each service or arrange multiple services in one desktop window. The statistics window shows usage history, and Windows notifications alert you at selected usage thresholds.
- Connections · Connect your own Claude, Codex, or Gemini account to view its quota. Antigravity monitoring uses the local IDE or the installed agy CLI. This is an independent app and uses unofficial service integrations.
- Release notes · Resize each widget or the docked window from 80% to 150%; text, icons, charts, and menus scale together. Added a sparkline docked layout and tidied the card layout in the widget style window. Fixed the Google sign-in window not opening during Claude login.

## 日本語

- Product name: SessionMeter
- Description: Claude、Codex、Gemini、Antigravity IDE のサブスクリプション使用枠とリセット時刻を、Windows のタスクトレイ、デスクトップウィジェット、統計ウィンドウで確認できます。ウィジェットを1つのウィンドウにまとめ、使用履歴を確認し、設定した使用率に達すると通知を受け取れます。Claude、Codex、Gemini には各サービスへのログインが必要です。Antigravity はローカルの IDE または agy CLI を使用します。SessionMeter は非公式の連携を使用する独立したアプリです。
- Release notes: 各ウィジェットとドックウィンドウの大きさを80～150%で調整できます。文字、アイコン、グラフ、メニューが同じ比率で変わります。ドックにスパークライン配置を追加し、ウィジェットスタイル画面のカード配置を整えました。Claude ログインで Google のウィンドウが開かない問題を修正しました。

## 简体中文

- Product name: SessionMeter
- Description: 在 Windows 系统托盘、桌面小组件和统计窗口中查看 Claude、Codex、Gemini 和 Antigravity IDE 的订阅配额及重置时间。可以将小组件合并到同一窗口、查看用量历史，并在达到设定的使用比例时收到通知。Claude、Codex 和 Gemini 需要登录各自的服务。Antigravity 使用本地 IDE 或 agy CLI。SessionMeter 是一款使用非官方集成的独立应用。
- Release notes: 可将各个小组件和停靠窗口的大小调整为 80% 至 150%，文字、图标、图表和菜单按相同比例缩放。停靠布局新增迷你折线图，并整理了小组件样式窗口的卡片排列。修复了登录 Claude 时 Google 窗口无法打开的问题。

## Deutsch

- Product name: SessionMeter
- Description: Zeige Abonnementkontingente und Zurücksetzungszeiten für Claude, Codex, Gemini und Antigravity IDE im Windows-Infobereich, in Desktop-Widgets und in der Statistik an. Gruppiere Widgets in einem Fenster, sieh dir den Nutzungsverlauf an und lass dich bei festgelegten Grenzwerten benachrichtigen. Für Claude, Codex und Gemini ist eine Anmeldung beim jeweiligen Dienst nötig. Antigravity verwendet die lokale IDE oder die agy-CLI. SessionMeter ist eine unabhängige App mit inoffiziellen Integrationen.
- Release notes: Jedes Widget und das angedockte Fenster lassen sich von 80 % bis 150 % skalieren; Text, Symbole, Diagramme und Menüs ändern sich gemeinsam. Neu ist ein Sparkline-Layout zum Andocken, und die Karten im Stilfenster sind einheitlich angeordnet. Behoben: Bei der Claude-Anmeldung öffnete sich das Google-Fenster nicht.

## Español

- Product name: SessionMeter
- Description: Consulta las cuotas de suscripción y los horarios de restablecimiento de Claude, Codex, Gemini y Antigravity IDE en la bandeja de Windows, los widgets del escritorio y la ventana de estadísticas. Agrupa los widgets en una ventana, revisa el historial de uso y recibe avisos al alcanzar los umbrales configurados. Claude, Codex y Gemini requieren iniciar sesión en el servicio correspondiente. Antigravity usa el IDE local o la CLI agy. SessionMeter es una aplicación independiente con integraciones no oficiales.
- Release notes: Cada widget y la ventana acoplada se pueden escalar del 80 % al 150 %; el texto, los iconos, los gráficos y los menús cambian a la vez. Se añade un diseño acoplado de minigráficos y se ordenan las tarjetas de la ventana de estilos. Se corrige que la ventana de Google no se abriera al iniciar sesión en Claude.

## 공통 정보

- 개인정보 처리방침 · https://soma0sd.github.io/Session-Meter/privacy.html
- 지원 · https://github.com/soma0sd/Session-Meter/issues
- 가격 · 무료
- 인증 참고 · 전통적인 Win32/Tauri 데스크톱 앱으로 트레이, 독립 창, 앱 데이터 및 WebView2 사용을 위해 `runFullTrust`가 필요합니다. Windows 시작 앱 등록은 사용자가 설정에서 선택합니다. 서비스 사용량은 연결한 계정 또는 로컬 Antigravity에서 조회하며 로그인 전에는 조회할 수 없습니다. Microsoft Store에서 앱을 업데이트합니다.
