import { SlidersHorizontal } from "lucide-react";
import { useEffect, useState } from "react";

import { sessionsShown, updateSettings, useSettings, type CloseAction, type StartScreen } from "../../../data/settings.ts";
import type { Backend, DeleteFolderReport } from "../../../platform/backend/index.ts";
import { BUTTON_SECONDARY, Segmented, SettingsRow, Switch } from "../../../ui/controls.tsx";
import { Rows, Section, type SettingsSectionDef } from "../Section.tsx";

export const GENERAL_SECTION = {
  id: "general",
  title: "일반",
  icon: SlidersHorizontal,
  render: ({ api, source }) => <GeneralSection api={api} demo={source === "demo"} />,
} as const satisfies SettingsSectionDef;

function GeneralSection({ api, demo }: { api: Backend; demo: boolean }) {
  const settings = useSettings();
  const sessions = sessionsShown(settings, demo);
  return (
    <Section title="일반" description="앱을 열 때의 화면과 실행 기록을 읽는 방식입니다.">
      <Rows>
        <SettingsRow
          label="창 닫기 (X)"
          description="트레이로 숨기거나 앱을 완전히 종료합니다. 작업 중인 에이전트가 있으면 종료 전에 알려 드립니다."
          control={<Segmented<CloseAction> label="창 닫기 동작" value={settings.closeAction} onChange={(closeAction) => updateSettings({ closeAction })} options={[
            { value: "ask", label: "물어보기" }, { value: "tray", label: "트레이" }, { value: "quit", label: "완전 종료" },
          ]} />}
        />
        <SettingsRow
          id="sessions-label"
          label="Claude Code 세션도 보기"
          description={
            demo
              ? "미리보기에서는 예시 세션 하나(블로그 프로젝트)를 보여 줍니다. 메인 대화가 총괄 자리에, 서브에이전트가 사무실의 사람으로 나옵니다."
              : "O로 보내지 않고 Claude Code에서 바로 한 작업도 최근 24시간 것을 읽기 전용으로 불러옵니다. 메인 대화는 총괄 자리에, 서브에이전트는 사무실의 사람으로 보이고 다음 할 일에도 잡힙니다. 대화 기록 폴더(projects)만 읽고 로그인 정보는 읽지 않습니다."
          }
          control={<Switch checked={sessions} onChange={(next) => updateSettings({ sessions: next })} labelledBy="sessions-label" />}
        />
        <SettingsRow
          label="시작 화면"
          description={
            settings.start === "last"
              ? "앱을 열면 지난번에 보던 프로젝트의 총괄 대화로 갑니다."
              : "앱을 열 때마다 에이전트 연결 화면부터 보여 줍니다."
          }
          control={
            <Segmented<StartScreen>
              label="시작 화면"
              value={settings.start}
              onChange={(start) => updateSettings({ start })}
              options={[
                { value: "last", label: "마지막 프로젝트" },
                { value: "onboarding", label: "에이전트 연결 화면" },
              ]}
            />
          }
        />
        <DeleteFolderRow api={api} />
        {/* What the app does, not a choice it does not offer yet. */}
        <SettingsRow
          label="실시간 갱신"
          description="이 PC의 O 실행 기록을 2초마다 읽고, 창이 가려져 있으면 쉽니다."
          control={<span className="text-xs text-muted-foreground tabular-nums">2초마다</span>}
        />
      </Rows>
    </Section>
  );
}

/** `o sweep` moves files it would lose into this folder before deleting (ADR-0054); Desktop\delete by default. */
function DeleteFolderRow({ api }: { api: Backend }) {
  const [report, setReport] = useState<DeleteFolderReport>();
  const [error, setError] = useState("");
  const [busy, setBusy] = useState(false);
  useEffect(() => { void api.deleteFolder().then(setReport, (e) => setError(`지금 위치를 읽지 못했습니다: ${String(e)}`)); }, [api]);
  const save = async (path: string | null) => {
    setBusy(true);
    try { setReport(await api.setDeleteFolder(path)); setError(""); }
    catch (e) { setError(`저장하지 못했습니다: ${String(e)}`); }
    finally { setBusy(false); }
  };
  const pick = async () => {
    const picked = await api.pickFolder?.("delete 폴더로 쓸 폴더 고르기");
    if (picked) await save(picked);
  };
  return (
    <SettingsRow
      label="delete 폴더"
      description={<>
        병합이 끝난 워크트리·브랜치를 정리할 때(<code>o sweep</code>) 지우기 전에 남겨 둘 파일과 보관 묶음을 옮겨 두는 곳입니다. 기본은 바탕화면의 delete 폴더이고, 폴더가 없으면 처음 옮길 때 만들고 그 경로를 알려 드립니다.
        {report && <span className="block break-all tabular-nums">
          지금: {report.path} ({report.custom ? "직접 고른 폴더" : "기본값"}{report.exists ? "" : ", 아직 없음"})
        </span>}
        {!api.pickFolder && <span className="block">폴더 고르기는 데스크톱 앱에서 쓸 수 있습니다. 터미널에서는 <code>o sweep --delete-folder &lt;전체 경로&gt;</code>.</span>}
        {error && <span role="alert" className="block text-destructive">{error}</span>}
      </>}
      control={<div className="flex gap-2">
        {api.pickFolder && <button type="button" className={BUTTON_SECONDARY} disabled={!report || busy} onClick={() => void pick()}>폴더 고르기</button>}
        <button type="button" className={BUTTON_SECONDARY} disabled={!report?.custom || busy} onClick={() => void save(null)}>기본으로</button>
      </div>}
    />
  );
}
