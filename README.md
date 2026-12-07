<h1 align="center">SessionMeter</h1>

<p align="center">
  Claude·Codex(ChatGPT)·Gemini·Antigravity IDE 구독 사용량을 시스템 트레이 아이콘·데스크톱 위젯·통계 창으로
  한눈에 관리하는 데스크톱 앱입니다.
  <br />
  <a href="https://v2.tauri.app/">Tauri v2</a> + Svelte로 제작했으며 MIT 라이선스로 배포합니다.
</p>

<p align="center">
  <a href="https://apps.microsoft.com/detail/9PC2WL8QS4W0"><strong>Microsoft Store에서 무료 설치</strong></a>
</p>

---

> [!WARNING]
> **비공식 도구이며 이용약관에 유의해야 합니다.**
> SessionMeter는 로그인된 본인 claude.ai 세션을 이용해 claude.ai 사용량 페이지와 동일한 데이터를
> 가져옵니다. 공식/공개 API가 아니며 Anthropic API 키를 사용하지 않습니다.
> Anthropic 소비자 약관은 봇·스크립트 등 자동 수단을 통한 서비스 접근과 데이터 수집을 제한하므로,
> 이 방식은 약관에 어긋날 수 있고 계정 제재 위험이 있습니다.
> 반드시 [Anthropic 소비자 약관](https://www.anthropic.com/legal/consumer-terms)을 확인하고
> **본인 책임**으로 사용하십시오. 본 프로젝트는 Anthropic과 무관하며, "Claude"는 Anthropic, PBC의
> 상표입니다. SessionMeter는 해당 상표를 제품명으로 사용하지 않으며, 호환 대상을 설명하기 위해서만
> "Claude"를 언급합니다.
>
> **Gemini는 훨씬 더 비공식적·실험적입니다.** 공식 API가 없어, 별도 프로세스로 띄운
> 내장 로그인 창에서 본인 Google 계정으로 로그인한 뒤 gemini.google.com/usage 페이지의 사용량 표시를
> 그대로 읽어옵니다(화면 스크래핑). Google은 임베드 브라우저의 로그인을 정책적으로 차단하므로, 이 창은
> 일반 브라우저처럼 보이도록 위장한 상태로 동작합니다. Google이 이를 다시 차단하면 로그인이 실패할 수
> 있으며, 페이지 구조가 바뀌면 수치가 잘못 표시되거나 조회가 실패할 수 있습니다. 반드시
> [Google 서비스 약관](https://policies.google.com/terms)을 확인하고 **본인 책임**으로 사용하십시오.
> "Gemini"는 Google LLC의 상표이며 본 프로젝트는 Google과 무관합니다.
>
> **Codex 역시 비공식 연동입니다.** 앱 본체와 분리된 전용 로그인 창에서 본인 ChatGPT 계정으로 로그인한 뒤
> `chatgpt.com` 세션과 비공개 구독 한도 응답을 읽습니다. 로그인 세션에서 얻은 짧은 OAuth 토큰은
> 사용량 조회에만 메모리에서 사용하고 저장하지 않습니다. OpenAI API 키, API 토큰 사용량,
> API 비용은 사용하지 않거나 추적하지 않습니다. 이 엔드포인트와 인증 쿠키 형식은 공개 계약이 아니므로
> 변경되면 로그인 또는 조회가 실패할 수 있습니다. 반드시 [OpenAI 이용약관](https://openai.com/policies/terms-of-use/)
> 을 확인하고 **본인 책임**으로 사용하십시오. "Codex"와 "ChatGPT"는 OpenAI의 상표이며 본 프로젝트는
> OpenAI와 무관합니다.
>
> **Antigravity IDE 모니터링 역시 비공식 기능입니다.** Antigravity IDE의 로컬 `language_server`
> 프로세스 API를 자동 감지하여 코딩 쿼터를 모니터링합니다. 별도의 로그인이 필요하지 않으며 Windows
> 환경만 지원합니다. Google Antigravity/AGY의 업데이트에 따라 동작이 달라질 수 있습니다.

## 기능

- **멀티 서비스 모니터링**: **Claude**, **Codex(ChatGPT 구독)**, **Gemini**, **Antigravity IDE**의 사용량을 한곳에서 모니터링합니다.
- **Claude 요금제 표기**: Max 5x는 Max로, Max 20x는 Ultra로 표시합니다. Ultra처럼 5시간 세션 한도가 없는 요금제에서는 주간 한도만 표시합니다.
- **Codex 구독 쿼터**: ChatGPT 계정으로 로그인해 Codex의 5시간 세션과 주간 구독 한도를 위젯·통계·이력에서 확인합니다. 5시간 세션 한도가 없는 요금제(예: ChatGPT Pro)에서는 주간 한도만 표시합니다. OpenAI API 사용량·비용과 추가 모델별 한도는 범위 밖입니다.
- **격리된 Codex 로그인**: ChatGPT 로그인·세션 확인·비동기 쿠키 캡처는 전용 프로세스에서 수행하고, 반환 쿠키는 앱 본체에서 OAuth bearer로 다시 검증한 뒤 DPAPI로 저장합니다. 로그인 페이지가 멈춰도 트레이·설정·위젯은 계속 동작합니다.
- **Antigravity IDE 자동 감지**: 별도 로그인 없이 로컬에서 실행 중인 Antigravity IDE를 자동 감지해 Gemini 및 3p(Claude/GPT) 모델군의 5시간·주간 코딩 쿼터를 추적합니다(Windows 전용). 위젯은 두 모델군의 5시간·주간 사용량을 선택한 위젯 스타일로 모델군마다 한 번씩 동시에 표시합니다(컴팩트 스타일은 좌우, 상세 스타일은 위아래 배치). 도킹 배치에서는 Gemini와 Claude/GPT를 별도 항목으로 표시합니다.
- **위젯 도킹과 배치 스타일**: 위젯 스타일 창의 "배치" 탭에서 여러 서비스의 사용량을 하나의 위젯 창 안에 모읍니다. 카드형·막대형·원형·추이형(스파크라인) 중에서 고르며, 어느 배치든 열 개수, 서비스별 표시 여부, 순서를 지정할 수 있습니다. 도킹 창은 헤더 없이 표시되고, 위젯을 우클릭하면 메뉴가 열립니다. 위젯 크기, 투명도, 항상 위 설정은 배치 탭에서 따로 관리합니다.
- **화면 이탈 자동 보정**: 위젯이나 도킹 창이 디스플레이 화면 밖으로 일부라도 나갈 경우 화면 안쪽 경계로 자동 보정하여 이동합니다.
- **트레이 아이콘**: 프로그램 이름과 버전을 깔끔하게 표시하며 테마를 따릅니다.
- **데스크톱 위젯**: 테두리 없는 항상 위(토글) 창입니다. 항상 위가 켜져 있으면 작업 표시줄에 나타나지 않고,
  끄면 일반 창처럼 작업 표시줄과 Alt+Tab 목록에 표시되어 다른 창에 가려져도 쉽게 다시 찾을 수 있습니다.
  서비스별로 제공되는 5시간·주간 사용량과 초기화까지 남은 시간을 보여 주며, 항상 위·이동 잠금 토글과
  통계·설정 바로가기 버튼이 있습니다. 위젯 스타일은 상세 4종과 컴팩트 11종, 총 15종 중에서 서비스별로 고릅니다. 컴팩트 스타일은 5시간·주간 초기화 시간을 각각 표시하고, 5시간 한도가 없는 서비스는 주간만 표시합니다. 위젯을 우클릭하면 메뉴가 열립니다.
- **통계 창**(트레이 더블클릭): 전체 사용 항목, 이력 차트, 소진 예측, 초기화 일정.
- **커스텀 테마 메뉴**(트레이 우클릭): 위젯 스타일, 통계, 설정, 종료 바로가기.
- **알림**: 사용량 80%·95% 도달 및 한도 초기화 시 데스크톱 알림.
- **다크/라이트/시스템 테마**: 트레이·위젯·통계·설정·메뉴에 일관 적용.
- **다국어 UI**: 한국어·영어·일본어·중국어 간체·독일어·스페인어. Windows 언어를 자동으로 감지하며 설정에서 직접 선택할 수 있습니다.
- **시작 시 자동 실행**과 단일 인스턴스 동작.
- 조절 가능한 **위젯 투명도**와 **위젯 크기**(80~150%, 글자·아이콘·그래프가 같은 비율로 변경).

## 트레이 조작

| 동작 | 결과 |
| --- | --- |
| 좌클릭 | 위젯 표시 / 숨김 |
| 더블클릭 | 통계 창 열기 |
| 우클릭 | 테마 메뉴 열기 |

## 요구 사항

- Windows 10/11(Windows 전용이며 macOS·Linux는 지원하지 않습니다).
- [WebView2 런타임](https://developer.microsoft.com/microsoft-edge/webview2/)(최신 Windows에는 기본 포함).

## 설치

SessionMeter는 Windows 10/11용 무료 앱입니다.

### Microsoft Store

Microsoft Store에 **세션미터**라는 이름으로 출시했습니다. [Microsoft Store에서 무료 설치](https://apps.microsoft.com/detail/9PC2WL8QS4W0)를 눌러 제품 페이지를 여십시오.

### GitHub Releases

1. **[최신 릴리스 페이지](https://github.com/soma0sd/Session-Meter/releases/latest)** 로 이동합니다.
2. **Assets** 목록에서 `SessionMeter_x.y.z_x64-setup.exe`(NSIS 설치 프로그램)를 내려받습니다
   (`x.y.z`는 버전 번호).
3. 내려받은 파일을 실행해 설치합니다. 서명되지 않은 빌드라 Windows SmartScreen 경고가 뜨면
   **추가 정보 → 실행**을 눌러 진행합니다.
4. 설치가 끝나면 앱이 시스템 트레이에 나타나고 위젯이 열립니다(기본 설정인 항상 위 상태에서는 작업 표시줄에 창이 뜨지 않음). 트레이 아이콘을
   **좌클릭**하면 위젯이, **우클릭**하면 메뉴가 열립니다.
5. 위젯 또는 설정 창에서 Claude, Codex 또는 Gemini에 로그인하면 사용량이 표시됩니다. Antigravity IDE는 실행 중이면 자동으로 연동됩니다.

| 설치 경로 | 업데이트 |
| --- | --- |
| GitHub Releases | 앱이 시작할 때와 이후 10분마다 업데이트를 확인합니다. 설치 버튼으로 수동 설치하거나, v1.7.1부터 **설정 → 업데이트 → GitHub 업데이트 자동 설치**를 켤 수 있습니다. 자동 설치가 끝나면 앱이 다시 시작됩니다. |
| Microsoft Store | Store의 앱 업데이트 설정에 따라 자동으로 설치합니다. 수동 확인은 Microsoft Store의 **다운로드**에서 할 수 있습니다. |

## 개발

사전 준비: [Rust](https://rustup.rs/), [Node.js](https://nodejs.org/) 20+,
[Tauri v2 사전 요구 사항](https://v2.tauri.app/start/prerequisites/).

```bash
npm install
npm run tauri dev      # 개발 모드 실행
npm run tauri build    # 릴리스 빌드 + 설치 프로그램(NSIS) 생성
```

프런트엔드 전용: `npm run build`(번들), `npm run check`(svelte-check).

## 문서

**[온라인 사용 설명서](https://soma0sd.github.io/Session-Meter/)**(한국어, GitHub Pages)를 참고하십시오.
소스는 [`docs/`](docs/)에 있습니다. 가져올 수 있는 데이터의 범위와 한계는
[`docs/DATA_CAPABILITIES.md`](docs/DATA_CAPABILITIES.md)를 참고하십시오.

### 관련 글

- [Rust·C++·Python CLI 구현 비교와 Rust 선택 이유](https://soma0sd.dev/blog/rust-vs-cpp-python-session-meter/): 계산부를 세 언어로 같은 사양으로 구현해 코드 길이·빌드·처리 속도를 비교한 기록
- [AI 코딩 도구 3종의 토큰 사용량 자동 집계](https://soma0sd.dev/blog/coding-agent-token-metering/): Claude Code·Codex·Antigravity 로컬 기록으로 사용량을 집계하는 방식

## 보안·프라이버시

- **서비스별 세션 분리 저장.** 로그인 창에서 얻은 Claude·Codex·Gemini 세션 쿠키는 OS 애플리케이션
  데이터 폴더의 사용자별 파일에 분리 저장됩니다. Claude는 호환성을 위해 `session.dat`, Codex는
  `session.codex.dat`, Gemini는 `session.gemini.dat`를 사용합니다. 각 쿠키는 해당 서비스
  (`claude.ai`, `chatgpt.com`, `gemini.google.com`)로의 HTTPS 요청에만 사용되며 저장소에 커밋되거나
  프로젝트로 전송되지 않습니다.
- **세션은 저장 시 암호화됩니다.** 각 세션 파일은 Windows 데이터 보호 API(DPAPI, 사용자
  범위)로 암호화되어 다른 사용자 계정·오프라인 디스크·복사된 백업에서 복호화할 수 없습니다.
  어느 경우든 로그인 상태에서 같은 사용자로 실행 중인 프로세스는 세션을 읽을 수 있는데, 이는 브라우저가
  자체 쿠키를 보관하는 방식과 같습니다. 서비스별 로그아웃하면 해당 세션 파일이 삭제됩니다.
- **텔레메트리 없음.** 로그인·사용량 조회·업데이트 확인을 위한 서비스 및 배포 서버 통신 외에 사용
  데이터를 수집하거나 전송하지 않습니다. Antigravity IDE 데이터는 로컬 loopback API에서만 읽습니다.
- 보안 문제 신고는 [`SECURITY.md`](SECURITY.md)를 참고하십시오.

## 로드맵

- 공식 Admin API 패널(개발자 API 토큰 사용량·비용(USD); Admin API 키 필요).
- 다중 계정.
- 사용 이력 CSV 내보내기.

## 라이선스

- 애플리케이션 코드: **MIT**([`LICENSE`](LICENSE) 참고).
- 번들 폰트(Noto Sans, Noto Sans KR): **SIL Open Font License 1.1**
  ([`THIRD_PARTY_LICENSES.md`](THIRD_PARTY_LICENSES.md) 참고).

## 면책 및 상표 고지

- SessionMeter는 claude.ai·chatgpt.com·gemini.google.com의 비공식 연동과 Antigravity IDE의
  비공개 로컬 API에 의존하므로 예고 없이 동작이 바뀔 수 있습니다. 본인 계정의 세션 또는 본인 PC의
  IDE로만 사용하고, [Anthropic 약관](https://www.anthropic.com/legal/consumer-terms),
  [OpenAI 이용약관](https://openai.com/policies/terms-of-use/),
  [Google 약관](https://policies.google.com/terms)을 확인한 뒤 본인 책임으로 사용하십시오.
- 본 프로젝트는 Anthropic·OpenAI·Google·Antigravity IDE 개발사와 제휴·후원·보증 관계가 없습니다.
  "Claude"·"Anthropic"은 Anthropic, PBC의, "Codex"·"ChatGPT"는 OpenAI의, "Gemini"는 Google LLC의,
  "Antigravity"는 해당 개발사의 상표이며 호환 대상을 설명하기 위해서만 사용되었습니다.
