# 데이터 능력

SessionMeter가 서비스별 사용량에 대해 얻을 수 있는 정보, 범위 밖 정보, 세션 처리 방식을 정리합니다.

## 서비스별 데이터 출처

| 서비스 | 출처와 인증 | 지원 범위 |
| --- | --- | --- |
| Claude | 설치된 Claude Code CLI: `claude -p "/usage" --output-format json`, 로그인 상태는 `claude auth status --json`. 인증은 CLI가 처리 | 요금제가 제공하는 5시간·주간 및 출력에서 발견되는 사용량 버킷 |
| Codex | 설치된 Codex CLI: `codex app-server`의 `account/rateLimits/read`, 로그인 상태는 `codex login status`. 인증은 CLI가 처리 | 요금제가 제공하는 5시간 세션·주간 한도 |
| Grok | 설치된 Grok CLI: `grok usage --json`. 인증은 CLI가 처리 | 질의 사용량과 초기화 시각(롤링 창 기준 추정) |
| Antigravity | 설치된 `agy` CLI: `agy -p "/usage" --output-format json` | Gemini 및 Claude/GPT 모델군의 코딩 쿼터, Windows 전용 |
| Gemini | `gemini.google.com/usage` 화면 스크래핑과 별도 프로세스 로그인 창 | 화면에 표시되는 구독 사용량, 실험적 기능 |

Claude·Codex·Grok·Antigravity는 사용자가 PC에 설치한 CLI를 하위 프로세스로 실행해 출력만 읽습니다. 앱은 이
서비스들의 쿠키·세션·OAuth 토큰·API 키를 읽거나 저장하지 않으며 해당 서비스의 웹 API를 직접 호출하지 않습니다.
로그인이 필요하면 앱의 "CLI 로그인 열기" 버튼이 각 CLI의 로그인 명령(`claude auth login`, `codex login`, `grok login`)을 실행하고 로그인은 CLI가 처리합니다.
CLI가 설치되어 있지 않거나 로그인되어 있지 않으면 해당 서비스는 조회하지 않고 설치·로그인 안내를 표시합니다.

CLI의 출력 형식과 `codex app-server` 같은 실험적 인터페이스는 공개 계약이 아니며 Gemini 연동도 공식 API가
아닙니다. CLI 업데이트나 서비스 정책 변경으로 조회가 실패하거나 수치가 달라질 수 있습니다.

## Claude 구독 사용량

`claude -p "/usage" --output-format json` 출력에서 사용률과 초기화 시각을 읽습니다. 출력은 고정 스키마가 아닌
`{utilization, resets_at}` 형태의 버킷을 동적으로 파싱하며, 남은 사용량은 `100 - utilization`으로 계산합니다.

| 필드 | 의미 | 사용처 |
| --- | --- | --- |
| 5시간 세션 사용률 %와 초기화 시각 | 5시간 창 | 트레이·위젯·통계 |
| 주간 사용률 %와 초기화 시각 | 주간 창 | 위젯·통계 |
| 기타 `{utilization, resets_at}` | 예: 모델군별 주간 한도 | 추가 버킷 표시 |
| 계정 표시명·이메일·요금제 | `claude auth status --json`이 제공하는 계정 정보 | 설정 계정 패널·통계 |

5시간 한도가 출력에 없는 요금제(Ultra 등)에서는 주간 사용률 하나만 트레이·위젯·통계에 표시합니다. 요금제 이름은
Max 5x는 Max, Max 20x는 Ultra로 표시합니다. 출력 구조는 공개 계약이 아니므로 요금제별 필드 구성은 바뀔 수 있습니다.

## Codex 구독 사용량

`codex app-server`와 JSON-RPC로 통신해 `account/rateLimits/read` 응답을 읽습니다. 앱은 ChatGPT 쿠키·세션·토큰을
다루지 않으며 인증은 Codex CLI가 처리합니다.

| 필드 | 의미 | 사용처 |
| --- | --- | --- |
| 한도 창의 사용률 %와 초기화 시각 | 5시간 세션 창과 주간 창 | 트레이·위젯·통계 |
| 한도 창 길이 | 세션 창(5시간)과 주간 창 식별 | 창 역할 판별 |
| 요금제 식별자 | CLI가 제공하는 ChatGPT 플랜 | 설정 계정 패널 |

창의 역할은 응답 필드 이름이 아니라 길이로 판별합니다. 5시간 세션 창은 요금제에 따라 제공되지 않을 수 있으며(예: ChatGPT
Pro), 이 경우 주간 창이 기본 창이 됩니다. 5시간·주간 외 길이의 추가 창은 표시하거나 이력에 저장하지 않습니다.

## 공통 계산과 범위

- **남은 사용량 %**: 버킷별 `max(0, 100 - utilization)`
- **초기화까지 남은 시간**: 서비스 응답의 초기화 시각 기준 실시간 카운트다운
- **로컬 사용 이력·소진 예측·알림**: 폴링 표본과 설정 기준으로 앱에서 계산
- **Codex 범위 제외**: OpenAI API 토큰 사용량·비용·조직 사용량, 별도 모델별 한도 및 `18000`·`604800`초가 아닌 추가 한도 창
- **Grok·Antigravity 범위 제외**: 각 CLI가 보고하지 않는 값(원시 토큰 수, 내부 한도값)
- **Claude 범위 제외**: Anthropic Admin API의 개발자 API 토큰 사용량·USD 비용, 원시 토큰 수와 내부 한도값
- **공식 API 대체 아님**: 각 서비스의 구독 세션 한도와 개발자 API 사용량은 서로 다른 지표

## 세션 저장·보안

Claude·Codex·Grok·Antigravity는 앱이 저장하는 쿠키·세션·토큰이 없습니다. 로그인 정보는 해당 CLI가 자체
정책으로 보관하며 앱은 접근하지 않습니다. Gemini만 로그인 세션을 저장하며, 쿠키는 전용 WebView2 프로필에,
로그인 마커는 `session.gemini.dat`에 보관합니다.

- **Windows 암호화**: 앱이 보관하는 세션 파일을 사용자 범위 Windows DPAPI로 보호. 다른 사용자·오프라인
  디스크·복사된 백업에서는 복호화 불가
- **같은 사용자 주의**: 로그인 상태에서 같은 사용자로 실행 중인 프로세스는 활성 세션에 접근 가능. 브라우저
  쿠키 저장 방식과 같은 보안 경계
- **세션 수명**: Gemini 로그아웃 시 해당 파일 삭제. 릴리스 빌드는 원시 출력·응답을 디스크에 저장하지 않음

앱이 직접 접속하는 곳은 Gemini 사용량 조회, 업데이트 확인(GitHub판), 변경 이력 조회,
Antigravity 조회 전 연결 확인(`oauth2.googleapis.com`, 계정 정보·토큰 미포함)뿐이며 그 외 사용 데이터를
수집하거나 전송하지 않습니다. Claude·Codex·Grok·Antigravity의 서버 통신은 해당 CLI가 수행합니다. 사용 전 각
서비스와 CLI의 이용약관을 확인하고 본인 계정과 본인 PC의 CLI로만 사용해야 합니다.
