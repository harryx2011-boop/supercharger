use super::{classify, is_microsoft, parse, Scope};

const HEADER_DE: &str = r#""HostName","TaskName","Next Run Time","Status","Logon Mode","Last Run Time","Last Result","Author","Task To Run","Start In","Comment","Scheduled Task State","Idle Time","Power Management","Run As User","Delete Task If Not Rescheduled","Stop Task If Runs X Hours and X Mins","Schedule","Schedule Type","Start Time","Start Date","End Date","Days","Months","Repeat: Every","Repeat: Until: Time","Repeat: Until: Duration","Repeat: Stop If Still Running""#;

fn row(name: &str, [next, status, last, result, author, run, state]: [&str; 7]) -> String {
    let tail = r#""Disabled","","harry","Disabled","72:00:00","Scheduling data is not available in this format.","At logon time","N/A","N/A","N/A","N/A","N/A","N/A","N/A","N/A","N/A""#;
    format!(r#""PC","{name}","{next}","{status}","Interactive only","{last}","{result}","{author}","{run}","N/A","N/A","{state}",{tail}"#)
}

fn sample() -> String {
    let rows = [
        HEADER_DE.to_string(),
        row(r"\Microsoft\Windows\Defrag\ScheduledDefrag", ["N/A", "Ready", "11/16/2026 3:00:00 AM", "0", "Microsoft Corporation", r"%windir%\system32\defrag.exe -c -h -o -$", "Enabled"]),
        row(r"\MicrosoftEdgeUpdateTaskMachineCore", ["11/16/2026 9:00:00 PM", "Ready", "N/A", "267011", "N/A", r#"C:\Edge\u.exe /c, "quoted arg" /ua"#, "Enabled"]),
        HEADER_DE.to_string(),
        row(r"\Vendor, Inc\Sync Tool", ["N/A", "Disabled", "11/1/2026 1:00:00 PM", "-2147020576", r"HARRY_PC\harry", "sync.exe", "Disabled"]),
        row(r"\MicrosoftEdgeUpdateTaskMachineCore", ["N/A", "Ready", "N/A", "0", "N/A", "dup.exe", "Enabled"]),
        row("", ["N/A", "Ready", "N/A", "0", "N/A", "second trigger row", "Enabled"]),
    ];
    rows.join("\r\n")
}

#[test]
fn s11_each_task_appears_once_with_all_fields_despite_repeated_headers_quotes_and_na() {
    let t = parse(&sample());
    assert_eq!(t.len(), 3, "{t:?}");
    let d = &t[0];
    assert_eq!((d.path.as_str(), d.name.as_str(), d.folder.as_str()), (r"\Microsoft\Windows\Defrag\ScheduledDefrag", "ScheduledDefrag", r"\Microsoft\Windows\Defrag"));
    assert_eq!((d.state.as_str(), d.enabled, d.last_result, d.next_run.as_deref()), ("Ready", true, Some(0), None));
    assert_eq!((d.last_run.as_deref(), d.author.as_deref()), (Some("11/16/2026 3:00:00 AM"), Some("Microsoft Corporation")));
    let e = &t[1];
    assert_eq!((e.folder.as_str(), e.next_run.as_deref(), e.last_run.as_deref(), e.last_result), ("\\", Some("11/16/2026 9:00:00 PM"), None, Some(267011)));
    let v = &t[2];
    assert_eq!((v.name.as_str(), v.state.as_str(), v.enabled, v.last_result), ("Sync Tool", "Disabled", false, Some(-2147020576)));
}

#[test]
fn s11_state_is_read_by_position_so_a_localized_pc_still_parses() {
    let fr = sample().replace("Enabled", "Activé").replace("Disabled", "Désactivé").replace("Ready", "Prêt");
    let t = parse(&fr);
    assert_eq!(t.len(), 3);
    assert_eq!((t[0].state.as_str(), t[0].enabled), ("Prêt", true));
    assert_eq!((t[2].state.as_str(), t[2].enabled), ("Désactivé", false));
}

#[test]
fn s12_only_the_microsoft_folder_is_microsoft() {
    assert!(is_microsoft(r"\Microsoft\Windows\Defrag\ScheduledDefrag"));
    assert!(is_microsoft(r"\microsoft\Office\Update"));
    assert!(!is_microsoft(r"\MicrosoftEdgeUpdateTaskMachineCore"));
    assert!(!is_microsoft(r"\Microsoft"));
    assert!(!is_microsoft(r"\Vendor\Microsoft\Thing"));
    let t = parse(&sample());
    let scopes: Vec<_> = t.iter().map(|x| classify(&x.path)).collect();
    assert_eq!(scopes, [Scope::Microsoft, Scope::ThirdParty, Scope::ThirdParty]);
}
