<h1 align="center">SessionMeter</h1>

<p align="center">
  Claude·Codex(ChatGPT)·Gemini·Antigravity IDE·Grok 구독 사용량을 시스템 트레이 아이콘·데스크톱 위젯·통계 창으로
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
> Claude·Codex·Grok·Antigravity의 사용량은 사용자 PC에 설치된 각 서비스의 CLI(`claude`·`codex`·`grok`·`agy`)를
> SessionMeter가 하위 프로세스로 실행하고 그 출력만 읽어 표시합니다. 앱은 이 서비스들의 쿠키·세션·OAuth 토큰을
> 읽거나 저장하지 않으며 claude.ai·chatgpt.com·grok.com의 웹 API를 직접 호출하지 않습니다. 인증과 서버 통신은
> 각 CLI가 처리합니다. 다만 CLI의 출력 형식과 실험적 인터페이스(`codex app-server` 등)는 공개 계약이 아니므로
> CLI 업데이트에 따라 조회가 실패하거나 수치가 달라질 수 있고, 각 서비스의 이용약관은 CLI를 통한 자동·반복 실행에도
> 적용될 수 있습니다. 반드시 [Anthropic 소비자 약관](https://www.anthropic.com/legal/consumer-terms),
> [OpenAI 이용약관](https://openai.com/policies/terms-of-use/),
> [Grok 이용약관](https://x.ai/legal/terms-of-service), [Antigravity 약관](https://antigravity.google/terms)을
> 확인하고 **본인 책임**으로 사용하십시오. Anthropic API 키·OpenAI API 키는 사용하지 않으며 API 토큰 사용량과
> 비용도 추적하지 않습니다.
>
> **Gemini는 훨씬 더 비공식적·실험적입니다.** 공식 API가 없어, 별도 프로세스로 띄운
> 내장 로그인 창에서 본인 Google 계정으로 로그인한 뒤 gemini.google.com/usage 페이지의 사용량 표시를
> 그대로 읽어옵니다(화면 스크래핑). Google은 임베드 브라우저의 로그인을 정책적으로 차단하므로, 이 창은
> 일반 브라우저처럼 보이도록 위장한 상태로 동작합니다. Google이 이를 다시 차단하면 로그인이 실패할 수
> 있으며, 페이지 구조가 바뀌면 수치가 잘못 표시되거나 조회가 실패할 수 있습니다. 반드시
> [Google 서비스 약관](https://policies.google.com/terms)을 확인하고 **본인 책임**으로 사용하십시오.
>
> 본 프로젝트는 Anthropic·OpenAI·Google·xAI와 무관합니다. "Claude"는 Anthropic, PBC의, "Codex"와
> "ChatGPT"는 OpenAI의, "Gemini"는 Google LLC의, "Grok"은 xAI의 상표입니다. SessionMeter는 해당 상표를
> 제품명으로 사용하지 않으며, 호환 대상을 설명하기 위해서만 언급합니다.

## 기능

- **멀티 서비스 모니터링**: **Claude**, **Codex(ChatGPT 구독)**, **Gemini**, **Antigravity IDE**, **Grok**의 사용량을 한곳에서 모니터링합니다.
- **Claude 요금제 표기**: Max 5x는 Max로, Max 20x는 Ultra로 표시합니다. Ultra처럼 5시간 세션 한도가 없는 요금제에서는 주간 한도만 표시합니다.
- **Codex 구독 쿼터**: 설치된 Codex CLI로 조회한 5시간 세션과 주간 구독 한도를 위젯·통계·이력에서 확인합니다. 5시간 세션 한도가 없는 요금제(예: ChatGPT Pro)에서는 주간 한도만 표시합니다. OpenAI API 사용량·비용과 추가 모델별 한도는 범위 밖입니다.
- **로컬 CLI 기반 조회**: Claude·Codex·Grok·Antigravity는 PC에 설치된 해당 CLI를 실행해 사용량을 읽습니다. 해당 CLI가 설치되어 있고 로그인되어 있어야 하며, 로그인이 필요하면 설정 계정 목록과 위젯에 표시되는 "CLI 로그인 열기" 버튼이 각 CLI의 로그인 명령(`claude auth login`, `codex login`, `grok login`)을 실행합니다. CLI가 없으면 조회하지 않고 설치 안내를, 로그인되어 있지 않으면 로그인 안내를 표시합니다.
- **Grok 구독 사용량**: Grok CLI(`grok usage --json`)로 질의 사용량과 초기화 시각을 조회해 위젯과 통계에서 확인할 수 있습니다.
- **Antigravity 코딩 쿼터**: 설치된 `agy` CLI(`agy -p "/usage"`)로 Gemini 및 3p(Claude/GPT) 모델군의 5시간·주간 코딩 쿼터를 추적합니다(Windows 전용). 별도 로그인 창은 없습니다. 위젯은 두 모델군의 5시간·주간 사용량을 선택한 위젯 스타일로 모델군마다 한 번씩 동시에 표시합니다(컴팩트 스타일은 좌우, 상세 스타일은 위아래 배치). 도킹 배치에서는 Gemini와 Claude/GPT를 별도 항목으로 표시합니다.
- **위젯 도킹과 배치 스타일**: 위젯 스타일 창의 "배치" 탭에서 여러 서비스의 사용량을 하나의 위젯 창 안에 모읍니다. 카드형·막대형·원형·추이형(스파크라인) 중에서 고르며, 어느 배치든 열 개수, 서비스별 표시 여부, 순서를 지정할 수 있습니다. 도킹 창은 헤더 없이 표시되고, 위젯을 우클릭하면 메뉴가 열립니다. 위젯 크기, 투명도, 항상 위 설정은 배치 탭에서 따로 관리합니다.
- **화면 이탈 자동 보정**: 위젯이나 도킹 창이 디스플레이 화면 밖으로 일부라도 나갈 경우 화면 안쪽 경계로 자동 보정하여 이동합니다.
- **트레이 아이콘**: 툴팁에 프로그램 이름과 버전을 표시합니다.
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
- 사용하려는 서비스의 CLI(Claude Code `claude`, `codex`, `grok`, `agy`)를 설치하고 로그인. SessionMeter는 CLI를 번들하지 않으며 PC에 설치된 CLI를 실행합니다. Gemini 구독만 CLI 없이 내장 로그인 창을 사용합니다.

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
5. 사용할 서비스의 CLI(`claude`·`codex`·`grok`·`agy`)를 설치하고 로그인하면 사용량이 표시됩니다. Gemini는 위젯 또는 설정 창의 로그인 창에서 본인 Google 계정으로 로그인합니다.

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

- **Claude·Codex·Grok·Antigravity 자격 증명을 다루지 않습니다.** 앱은 이 서비스들의 쿠키·세션·OAuth 토큰·API 키를
  읽거나 저장하지 않습니다. 인증은 사용자가 설치한 각 CLI가 처리하며, 앱은 CLI의 출력만 읽습니다.
- **Gemini 세션만 저장합니다.** Gemini 쿠키는 전용 WebView2 프로필에 저장되고, 앱은 `session.gemini.dat`에
  로그인 여부를 나타내는 마커를 저장합니다. 로그아웃하면 해당 세션 파일을 삭제합니다.
- **저장 시 암호화.** 앱이 보관하는 세션 파일은 Windows 데이터 보호 API(DPAPI, 사용자 범위)로 암호화되어 다른
  사용자 계정·오프라인 디스크·복사된 백업에서 복호화할 수 없습니다. 로그인 상태에서 같은 사용자로 실행 중인
  프로세스는 세션을 읽을 수 있는데, 이는 브라우저가 자체 쿠키를 보관하는 방식과 같습니다.
- **텔레메트리 없음.** 앱이 직접 접속하는 곳은 업데이트 확인(GitHub 배포판), 변경 이력 조회(GitHub), Gemini
  사용량 조회뿐입니다. Claude·Codex·Grok·Antigravity의 서비스 통신은 해당 CLI가 수행합니다. 사용 데이터를
  수집하거나 전송하지 않습니다.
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

- SessionMeter는 각 서비스의 CLI 출력(Claude·Codex·Grok·Antigravity)과 gemini.google.com의 비공식 화면 읽기(Gemini)에
  의존하므로 예고 없이 동작이 바뀔 수 있습니다. 본인 계정과 본인 PC의 CLI로만 사용하고,
  [Anthropic 약관](https://www.anthropic.com/legal/consumer-terms),
  [OpenAI 이용약관](https://openai.com/policies/terms-of-use/),
  [Google 약관](https://policies.google.com/terms),
  [Grok 이용약관](https://x.ai/legal/terms-of-service)을 확인한 뒤 본인 책임으로 사용하십시오.
- 본 프로젝트는 Anthropic·OpenAI·Google·xAI·Antigravity 개발사와 제휴·후원·보증 관계가 없습니다.
  "Claude"·"Anthropic"은 Anthropic, PBC의, "Codex"·"ChatGPT"는 OpenAI의, "Gemini"는 Google LLC의,
  "Grok"은 xAI의, "Antigravity"는 해당 개발사의 상표이며 호환 대상을 설명하기 위해서만 사용되었습니다.
