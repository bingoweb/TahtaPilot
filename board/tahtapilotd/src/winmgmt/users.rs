//! The accounts of a Windows board (ADR 0031): new ones, passwords, rights,
//! closing and deleting. There is always one left that may manage the board.
//! What the page writes goes to PowerShell in the environment, never in the
//! script.
//!
//! The account that is logged in by itself after the start (ADR 0054) has its
//! password in Windows' own secret store, never in the registry.

use std::time::Duration;

use serde_json::Value;

use super::{Answer, Failure, cache, shell};

const WITHIN: Duration = Duration::from_secs(90);
/// A profile of years on a slow disk takes its time.
const DELETING: Duration = Duration::from_mins(10);
/// The codes the scripts throw, as the page words them.
const CODES: [&str; 13] = [
    "yok",
    "hesap-var",
    "son-yonetici",
    "acilis-hesabi",
    "hesap-kapali",
    "hesap-kilitli",
    "parola-suresi",
    "acilis-kapandi",
    "microsoft-hesabi",
    "parola-yanlis",
    "oturumu-acik",
    "dosyalar-kaldi",
    "olmadi",
];
/// One change at a time: two of them would each count the other's manager.
static CHANGE: tokio::sync::Mutex<()> = tokio::sync::Mutex::const_new(());

pub(super) async fn answer(what: &str, with: &Value) -> Answer {
    let (script, values) = asked(what, with)?;
    let values: Vec<(&str, &str)> = values.iter().map(|(n, v)| (*n, v.as_str())).collect();
    let within = if what == "delete" { DELETING } else { WITHIN };
    // Not queued: a long deletion would leave a change waiting that runs after
    // the page has given up on it.
    let _one = CHANGE
        .try_lock()
        .map_err(|_| Failure::new("hesap-suruyor", ""))?;
    // Only these two reach the secret store; compiling for it takes a second.
    let secret = if matches!(what, "auto" | "password") {
        SECRET
    } else {
        ""
    };
    let script = format!("{FIND}\n{secret}\n{KEEP}\n{script}");
    let done = shell::run_with(&script, &values, within).await;
    // What the lists say is not true any more, whichever way it went.
    cache::forget("users");
    cache::forget("login");
    match done {
        Ok(_) => Ok(Value::Null),
        Err(e) => Err(told(e)),
    }
}

/// A thrown `TP:code` is the page's code; anything else stays as it is.
fn told(e: Failure) -> Failure {
    let code = e
        .detail
        .split_once("TP:")
        .map(|(_, rest)| rest.split(|c: char| !(c.is_ascii_lowercase() || c == '-')))
        .and_then(|mut words| words.next());
    match code.and_then(|c| CODES.iter().find(|k| **k == c)) {
        Some(code) => Failure::new(code, ""),
        None => e,
    }
}

type Values = Vec<(&'static str, String)>;

/// The script of one request and what it reads from its environment.
fn asked(what: &str, with: &Value) -> Result<(&'static str, Values), Failure> {
    let user = with["user"].as_str().unwrap_or_default();
    let on = || with["on"].as_bool().ok_or_else(|| Failure::wrong("on"));
    // Nobody by itself: no account is asked about.
    if what == "auto" && with.get("user").is_some_and(Value::is_null) {
        return Ok((AUTO_OFF, Vec::new()));
    }
    if what == "new" {
        let values = vec![
            ("TP_USER", new_name(user)?),
            ("TP_NAME", name(with)?),
            ("TP_SECRET", password(with)?),
            ("TP_ON", flag(with["admin"] == true)),
        ];
        return Ok((NEW, values));
    }
    let mut values = vec![("TP_USER", old_name(user)?)];
    let script = match what {
        "auto" => {
            values.push(("TP_SECRET", opening(with)?));
            AUTO_ON
        }
        "password" => {
            values.push(("TP_SECRET", password(with)?));
            PASSWORD
        }
        "name" => {
            values.push(("TP_NAME", name(with)?));
            NAME
        }
        "admin" => {
            values.push(("TP_ON", flag(on()?)));
            ADMIN
        }
        "lock" => {
            values.push(("TP_ON", flag(on()?)));
            LOCK
        }
        "delete" => {
            values.push(("TP_ON", flag(with["files"] == true)));
            DELETE
        }
        _ => return Err(Failure::new("bilinmiyor", what)),
    };
    Ok((script, values))
}

fn flag(on: bool) -> String {
    if on { "1" } else { "0" }.to_owned()
}

/// An account that is there. What Windows allows in no name is refused,
/// wildcards among it.
fn old_name(user: &str) -> Result<String, Failure> {
    let odd = |c: char| c.is_control() || "\"/\\[]:;|=,+*?<>".contains(c);
    if user.is_empty() || user.len() > 64 || user.contains(odd) {
        return Err(Failure::wrong("user"));
    }
    Ok(user.to_owned())
}

/// Windows lets a local account's name be twenty characters long.
fn new_name(user: &str) -> Result<String, Failure> {
    let plain = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit() || b == b'-';
    let begins = user.starts_with(|c: char| c.is_ascii_lowercase());
    if !begins || user.len() > 20 || !user.bytes().all(plain) {
        return Err(Failure::new("hesap-adi", ""));
    }
    Ok(user.to_owned())
}

fn password(with: &Value) -> Result<String, Failure> {
    let fits =
        |p: &&str| (6..=127).contains(&p.chars().count()) && !p.chars().any(char::is_control);
    let password = with["password"].as_str().filter(fits);
    password
        .map(str::to_owned)
        .ok_or_else(|| Failure::new("hesap-parola", ""))
}

/// The password an account has now, to be checked and kept: it may have none.
fn opening(with: &Value) -> Result<String, Failure> {
    let fits = |p: &&str| p.chars().count() <= 127 && !p.chars().any(char::is_control);
    let password = with["password"].as_str().filter(fits);
    password
        .map(str::to_owned)
        .ok_or_else(|| Failure::wrong("password"))
}

fn name(with: &Value) -> Result<String, Failure> {
    let name = with["name"].as_str().unwrap_or_default().trim();
    if name.is_empty() || name.chars().count() > 60 || name.contains(char::is_control) {
        return Err(Failure::new("hesap-gorunen", ""));
    }
    Ok(name.to_owned())
}

/// The one account asked about, the managers, and who opens by itself. The
/// built-in groups are found by their numbers: their names are in the system's
/// language. The password is put together letter by letter and written with
/// the registry's own call: a command's arguments may be logged.
const FIND: &str = r"
$name = $env:TP_USER
$found = @(Get-LocalUser | Where-Object { $_.Name -eq $name })
if ($found.Count -gt 1) { throw 'TP:yok' }
$one = $null
if ($found.Count -eq 1) { $one = $found[0] }
$managers = @()
try { $managers = @(Get-LocalGroupMember -SID 'S-1-5-32-544' | ForEach-Object { $_.SID.Value }) } catch { }
if (-not $managers) {
  $group = (New-Object System.Security.Principal.SecurityIdentifier 'S-1-5-32-544').Translate([System.Security.Principal.NTAccount]).Value.Split('\')[1]
  $managers = @(([ADSI]('WinNT://./' + $group + ',group')).Invoke('Members') | ForEach-Object {
    (New-Object System.Security.Principal.SecurityIdentifier ([byte[]]$_.GetType().InvokeMember('objectSid', 'GetProperty', $null, $_, $null), 0)).Value })
}
$winlogon = 'SOFTWARE\Microsoft\Windows NT\CurrentVersion\Winlogon'
$key = Get-ItemProperty ('HKLM:\' + $winlogon) -ErrorAction SilentlyContinue
$auto = [bool]($one -and $key -and $key.AutoAdminLogon -eq '1' -and (([string]$key.DefaultUserName) -split '\\')[-1] -eq $one.Name -and @('', '.', $env:COMPUTERNAME) -contains [string]$key.DefaultDomainName)
function Need-Account { if (-not $one -or $one.SID.Value -match '-50[134]$') { throw 'TP:yok' } }
function Need-Manager {
  if ($managers -notcontains $one.SID.Value) { return }
  $others = @(Get-LocalUser | Where-Object { $_.Enabled -and $_.SID.Value -ne $one.SID.Value -and $managers -contains $_.SID.Value })
  if ($others.Count -eq 0) { throw 'TP:son-yonetici' }
}
function Need-NotAuto { if ($auto) { throw 'TP:acilis-hesabi' } }
function Get-Secret {
  $secret = New-Object System.Security.SecureString
  foreach ($letter in ([string]$env:TP_SECRET).ToCharArray()) { $secret.AppendChar($letter) }
  $secret
}
";

/// Windows' secret store and its check of a password, as the registry names
/// them: `DefaultPassword` there is what the start of Windows reads. Compiled
/// only for the requests that need it.
const SECRET: &str = r#"
Add-Type -TypeDefinition @'
using System;
using System.ComponentModel;
using System.Runtime.InteropServices;
public static class TahtaPilotSecret {
  [StructLayout(LayoutKind.Sequential)] struct Text { public ushort Length; public ushort Room; public IntPtr Buffer; }
  [StructLayout(LayoutKind.Sequential)] struct Attributes { public int Length; public IntPtr Root; public IntPtr Name; public uint Flags; public IntPtr Security; public IntPtr Quality; }
  [DllImport("advapi32.dll")] static extern uint LsaOpenPolicy(IntPtr system, ref Attributes attributes, uint access, out IntPtr policy);
  [DllImport("advapi32.dll")] static extern uint LsaStorePrivateData(IntPtr policy, ref Text key, ref Text data);
  [DllImport("advapi32.dll")] static extern uint LsaOpenSecret(IntPtr policy, ref Text name, uint access, out IntPtr secret);
  [DllImport("advapi32.dll")] static extern uint LsaDelete(IntPtr handle);
  [DllImport("advapi32.dll")] static extern uint LsaClose(IntPtr handle);
  [DllImport("advapi32.dll")] static extern int LsaNtStatusToWinError(uint status);
  [DllImport("advapi32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool LogonUserW(string user, string domain, IntPtr password, int type, int provider, out IntPtr token);
  [DllImport("kernel32.dll")] static extern bool CloseHandle(IntPtr handle);

  static Text Of(string s) {
    Text t = new Text();
    t.Buffer = Marshal.StringToHGlobalUni(s);
    t.Length = (ushort)(s.Length * 2);
    t.Room = (ushort)(s.Length * 2 + 2);
    return t;
  }

  // 0 when the password is the account's, else Windows' number for why not.
  public static int Check(string user, string password) {
    IntPtr secret = Marshal.StringToHGlobalUni(password);
    try {
      IntPtr token;
      if (!LogonUserW(user, ".", secret, 2, 0, out token)) return Marshal.GetLastWin32Error();
      CloseHandle(token);
      return 0;
    } finally { Marshal.ZeroFreeGlobalAllocUnicode(secret); }
  }

  // Takes the secret away whole, with the value it held before, and writes the
  // new one if there is one. Storing "nothing" over it would keep the old one.
  public static void Keep(string name, string value) {
    Attributes attributes = new Attributes();
    IntPtr policy;
    uint status = LsaOpenPolicy(IntPtr.Zero, ref attributes, 0x20, out policy);
    if (status != 0) throw new Win32Exception(LsaNtStatusToWinError(status));
    Text key = Of(name);
    Text kept = new Text();
    try {
      IntPtr old;
      status = LsaOpenSecret(policy, ref key, 0x10000, out old);
      if (status == 0) {
        status = LsaDelete(old);
        if (status != 0) LsaClose(old);
      } else if (status == 0xC0000034) status = 0;
      if (status != 0) throw new Win32Exception(LsaNtStatusToWinError(status));
      if (value == null) return;
      kept = Of(value);
      status = LsaStorePrivateData(policy, ref key, ref kept);
      if (status != 0) throw new Win32Exception(LsaNtStatusToWinError(status));
    } finally {
      if (kept.Buffer != IntPtr.Zero) Marshal.ZeroFreeGlobalAllocUnicode(kept.Buffer);
      Marshal.FreeHGlobal(key.Buffer);
      LsaClose(policy);
    }
  }
}
'@
"#;

/// The steps that touch the computer itself; the tests put their own in place.
const KEEP: &str = r"
$at = 'HKLM:\' + $winlogon
function Test-Secret {
  $why = [TahtaPilotSecret]::Check($one.Name, [string]$env:TP_SECRET)
  # A blank password is refused to services even when it is the right one.
  if ($why -eq 0 -or ($why -eq 1327 -and -not $env:TP_SECRET)) { return }
  if ($why -eq 1326) { throw 'TP:parola-yanlis' }
  if ($why -eq 1909) { throw 'TP:hesap-kilitli' }
  if (@(1330, 1907) -contains $why) { throw 'TP:parola-suresi' }
  throw ('Windows oturum denetimi: ' + $why)
}
function Save-AutoPassword {
  [TahtaPilotSecret]::Keep('DefaultPassword', [string]$env:TP_SECRET)
  Remove-ItemProperty $at -Name DefaultPassword -ErrorAction SilentlyContinue
}
# Off while the password and the name are changed: cut short, the board shows
# the login screen instead of trying one account with another's password.
function Stop-Auto { Set-ItemProperty $at -Name AutoAdminLogon -Value '0' }
function Set-Auto {
  Set-ItemProperty $at -Name DefaultUserName -Value $one.Name
  Set-ItemProperty $at -Name DefaultDomainName -Value $env:COMPUTERNAME
  Remove-ItemProperty $at -Name AutoLogonCount -ErrorAction SilentlyContinue
  Set-ItemProperty $at -Name AutoAdminLogon -Value '1'
}
function Clear-Auto {
  Stop-Auto
  Remove-ItemProperty $at -Name DefaultPassword -ErrorAction SilentlyContinue
  # A plain $null arrives in .NET as an empty word, which would be kept.
  [TahtaPilotSecret]::Keep('DefaultPassword', [NullString]::Value)
}
";

/// Refused before anything changes: a password that is not the account's would
/// leave the board at the login screen. A Microsoft account logs in by its
/// address, which this does not know. A password that ran out would stop the
/// board at the change screen, so the account's no longer does.
const AUTO_ON: &str = r"
Need-Account
if (-not $one.Enabled) { throw 'TP:hesap-kapali' }
if ([string]$one.PrincipalSource -eq 'MicrosoftAccount') { throw 'TP:microsoft-hesabi' }
Test-Secret
Set-LocalUser -SID $one.SID -PasswordNeverExpires $true
Stop-Auto
Save-AutoPassword
Set-Auto
";

const AUTO_OFF: &str = "Clear-Auto";

const NEW: &str = r"
if ($one) { throw 'TP:hesap-var' }
$made = New-LocalUser -Name $name -FullName $env:TP_NAME -Password (Get-Secret) -PasswordNeverExpires
try {
  Add-LocalGroupMember -SID 'S-1-5-32-545' -Member $made
  if ($env:TP_ON -eq '1') { Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $made }
} catch {
  Remove-LocalUser -SID $made.SID
  throw
}
";

/// The account that opens by itself has its password kept by Windows, so the
/// new one is kept there too: otherwise the board would stop at the login
/// screen.
const PASSWORD: &str = r"
Need-Account
Set-LocalUser -SID $one.SID -Password (Get-Secret)
if ($auto) {
  # Not kept, the old one would be tried at every start.
  try { Save-AutoPassword } catch { Stop-Auto; throw 'TP:acilis-kapandi' }
}
";

const NAME: &str = r"
Need-Account
Set-LocalUser -SID $one.SID -FullName $env:TP_NAME
";

const ADMIN: &str = r"
Need-Account
$is = $managers -contains $one.SID.Value
if ($env:TP_ON -eq '1') {
  if (-not $is) { Add-LocalGroupMember -SID 'S-1-5-32-544' -Member $one }
} else {
  Need-Manager
  if ($is) { Remove-LocalGroupMember -SID 'S-1-5-32-544' -Member $one }
}
";

/// `on` closes the account.
const LOCK: &str = r"
Need-Account
if ($env:TP_ON -eq '1') {
  Need-Manager
  Need-NotAuto
  Disable-LocalUser -SID $one.SID
} else {
  Enable-LocalUser -SID $one.SID
}
";

/// The account goes first, its files after it: cut short, files are left over
/// rather than an account without them.
const DELETE: &str = r#"
Need-Account
Need-Manager
Need-NotAuto
$folder = Get-CimInstance Win32_UserProfile -Filter ("SID='" + $one.SID.Value + "'")
if ($folder -and $folder.Loaded) { throw 'TP:oturumu-acik' }
Remove-LocalUser -SID $one.SID
if ($env:TP_ON -eq '1' -and $folder) {
  try { $folder | Remove-CimInstance } catch { throw 'TP:dosyalar-kaldi' }
}
"#;

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::*;

    #[test]
    fn requests_are_checked_and_words_stay_out_of_the_script() {
        let good = json!({ "user": "ayse", "name": "Ayşe", "password": "gizli12", "admin": true });
        let (script, values) = asked("new", &good).unwrap();
        assert!(!script.contains("ayse") && !script.contains("gizli12"));
        assert!(values.contains(&("TP_ON", "1".to_owned())));
        let (script, values) = asked("auto", &good).unwrap();
        assert!(
            !script.contains("gizli12") && values.contains(&("TP_SECRET", "gizli12".to_owned()))
        );
        let none = json!({ "user": "ayse", "password": "" });
        assert_eq!(asked("auto", &none).unwrap().0, AUTO_ON);
        assert_eq!(asked("auto", &json!({ "user": null })).unwrap().0, AUTO_OFF);
        assert_eq!(asked("auto", &json!({})).unwrap_err().code, "istek");
        for (what, with, code) in [
            ("new", json!({ "user": "Ayşe" }), "hesap-adi"),
            (
                "new",
                json!({ "user": "a-very-long-account-name" }),
                "hesap-adi",
            ),
            (
                "password",
                json!({ "user": "ayse", "password": "kisa" }),
                "hesap-parola",
            ),
            (
                "name",
                json!({ "user": "ayse", "name": " " }),
                "hesap-gorunen",
            ),
            ("auto", json!({ "user": "ayse" }), "istek"),
            (
                "auto",
                json!({ "user": "ayse", "password": "a\nb" }),
                "istek",
            ),
            ("admin", json!({ "user": "ayse" }), "istek"),
            ("lock", json!({ "user": "", "on": true }), "istek"),
            // A wildcard would act on several accounts at once.
            ("lock", json!({ "user": "o*", "on": true }), "istek"),
            ("delete", json!({ "user": "[!a]?" }), "istek"),
            ("format", json!({ "user": "ayse" }), "bilinmiyor"),
        ] {
            assert_eq!(asked(what, &with).unwrap_err().code, code, "{what} {with}");
        }
    }

    #[test]
    fn a_thrown_code_is_the_pages() {
        let said = |d: &str| told(Failure::new("olmadi", d)).code;
        assert_eq!(said("TP:son-yonetici"), "son-yonetici");
        assert_eq!(said("x : TP:oturumu-acik At line:3"), "oturumu-acik");
        assert_eq!(said("TP:uydurma"), "olmadi");
        assert_eq!(said("access denied"), "olmadi");
    }

    /// A computer of three accounts in PowerShell's own words: nothing of the
    /// real one is read or changed. `yonetici` is the only manager and
    /// `acilis` opens by itself.
    const WORLD: &str = r"
$did = @()
function Person($n, $sid) { [pscustomobject]@{ Name = $n; Enabled = -not $env:TP_CLOSED; PrincipalSource = $(if ($env:TP_ONLINE) { 'MicrosoftAccount' } else { 'Local' }); SID = [pscustomobject]@{ Value = $sid } } }
$all = @((Person 'yonetici' 'S-1-5-21-1-1001'), (Person 'acilis' 'S-1-5-21-1-1002'), (Person 'ogretmen' 'S-1-5-21-1-1003'))
function Get-LocalUser { $all }
function Get-LocalGroupMember { $all[0] }
function Get-ItemProperty { [pscustomobject]@{ AutoAdminLogon = '1'; DefaultUserName = 'PC\acilis' } }
function Get-CimInstance { [pscustomobject]@{ Loaded = [bool]$env:TP_LOADED } }
function Remove-CimInstance { if ($env:TP_STUCK) { throw 'x' }; $script:did += 'files' }
function New-LocalUser { $script:did += 'new'; Person 'yeni' 'S-1-5-21-1-1004' }
function Set-LocalUser { $script:did += 'set' }
function Remove-LocalUser { $script:did += 'remove' }
function Disable-LocalUser { $script:did += 'close' }
function Enable-LocalUser { $script:did += 'open' }
function Add-LocalGroupMember { $script:did += 'join' }
function Remove-LocalGroupMember { $script:did += 'leave' }
";

    const STUBS: &str = r"
function Test-Secret { if ($env:TP_SECRET -ne 'yeni-parola') { throw 'TP:parola-yanlis' }; $script:did += 'checked' }
function Save-AutoPassword { $script:did += 'keep' }
function Stop-Auto { }
function Set-Auto { $script:did += ('auto:' + $one.Name) }
function Clear-Auto { $script:did += 'none' }
";

    /// What the request's script did in that computer, or the code it threw.
    async fn in_the_world(what: &str, with: Value, extra: &[(&str, &str)]) -> String {
        let (script, values) = asked(what, &with).unwrap();
        let mut values: Vec<(&str, &str)> = values.iter().map(|(n, v)| (*n, v.as_str())).collect();
        values.extend_from_slice(extra);
        // The secret store and the registry are never touched: replaced too.
        let script = format!("{WORLD}\n{FIND}\n{KEEP}\n{STUBS}\n{script}\n$did -join ' '");
        match shell::run_with(&script, &values, WITHIN).await {
            Ok(did) => did,
            Err(e) => told(e).code.to_owned(),
        }
    }

    #[tokio::test]
    async fn nobody_is_locked_out_of_the_board() {
        let of = |user: &str| json!({ "user": user, "on": true, "files": true, "password": "yeni-parola" });
        let off = |user: &str| json!({ "user": user, "on": false });
        let closed: &[(&str, &str)] = &[("TP_CLOSED", "1")];
        let online: &[(&str, &str)] = &[("TP_ONLINE", "1")];
        let wrong = |user: &str| json!({ "user": user, "password": "baska" });
        let loaded: &[(&str, &str)] = &[("TP_LOADED", "1")];
        let stuck: &[(&str, &str)] = &[("TP_STUCK", "1")];
        for (what, with, extra, said) in [
            ("lock", of("yonetici"), &[][..], "son-yonetici"),
            ("delete", of("yonetici"), &[], "son-yonetici"),
            ("admin", off("yonetici"), &[], "son-yonetici"),
            ("lock", of("acilis"), &[], "acilis-hesabi"),
            ("delete", of("acilis"), &[], "acilis-hesabi"),
            ("password", of("acilis"), &[], "set keep"),
            (
                "auto",
                of("ogretmen"),
                &[],
                "checked set keep auto:ogretmen",
            ),
            ("auto", wrong("ogretmen"), &[], "parola-yanlis"),
            ("auto", of("ogretmen"), closed, "hesap-kapali"),
            ("auto", of("ogretmen"), online, "microsoft-hesabi"),
            ("auto", of("yok-boyle"), &[], "yok"),
            ("auto", json!({ "user": null }), &[], "none"),
            ("password", of("ogretmen"), &[], "set"),
            ("lock", of("ogretmen"), &[], "close"),
            ("delete", of("ogretmen"), loaded, "oturumu-acik"),
            ("delete", of("ogretmen"), &[], "remove files"),
            ("delete", of("ogretmen"), stuck, "dosyalar-kaldi"),
            ("delete", of("yok-boyle"), &[], "yok"),
        ] {
            let did = in_the_world(what, with, extra).await;
            assert_eq!(did, said, "{what} {extra:?}");
        }
    }

    /// The computer's own steps as they are, over a made-up secret store and
    /// registry: what they did, in order.
    async fn switched(script: &str, why: u32, password: &str, extra: &str) -> String {
        const STORE: &str = r#"
Add-Type -TypeDefinition 'using System.Collections.Generic; public static class TahtaPilotSecret {
  public static int Why; public static bool Broken; public static List<string> Did = new List<string>();
  public static int Check(string user, string password) { return Why; }
  public static void Keep(string name, string value) { if (Broken) throw new System.Exception(); Did.Add("secret:" + value); } }'
function Set-ItemProperty($at, $Name, $Value) { [TahtaPilotSecret]::Did.Add("$Name=$Value") }
function Remove-ItemProperty { }
function Set-LocalUser { [TahtaPilotSecret]::Did.Add('account') }
"#;
        let script = format!(
            "{WORLD}\n{STORE}\n[TahtaPilotSecret]::Why = {why}\n{extra}\n$env:COMPUTERNAME = 'PC'\n{FIND}\n{KEEP}\n\
             try {{ {script} }} catch {{ [TahtaPilotSecret]::Did.Add([string]$_) }}\n[TahtaPilotSecret]::Did -join ' '"
        );
        let values = [("TP_USER", "ogretmen"), ("TP_SECRET", password)];
        shell::run_with(&script, &values, WITHIN).await.unwrap()
    }

    #[tokio::test]
    async fn the_automatic_logon_is_off_until_everything_is_in_place() {
        let on = "account AutoAdminLogon=0 secret:gizli DefaultUserName=ogretmen DefaultDomainName=PC AutoAdminLogon=1";
        assert_eq!(switched(AUTO_ON, 0, "gizli", "").await, on);
        // A blank password is the account's when Windows only forbids its use.
        let blank = on.replace("secret:gizli", "secret:");
        assert_eq!(switched(AUTO_ON, 1327, "", "").await, blank);
        for (why, code) in [
            (1326, "TP:parola-yanlis"),
            (1327, "Windows oturum denetimi: 1327"),
            (1909, "TP:hesap-kilitli"),
            (1907, "TP:parola-suresi"),
        ] {
            assert_eq!(switched(AUTO_ON, why, "gizli", "").await, code);
        }
        // The store fails: the board is left at the login screen, and told so.
        let broken = "[TahtaPilotSecret]::Broken = $true";
        let did = switched(AUTO_ON, 0, "gizli", broken).await;
        assert!(
            did.starts_with("account AutoAdminLogon=0 ") && !did.contains("=1"),
            "{did}"
        );
        let auto = "$broken = $true\nfunction Get-ItemProperty { [pscustomobject]@{ AutoAdminLogon = '1'; DefaultUserName = 'ogretmen' } }\n[TahtaPilotSecret]::Broken = $true";
        let did = switched(PASSWORD, 0, "yeni-parola", auto).await;
        assert_eq!(did, "account AutoAdminLogon=0 TP:acilis-kapandi");
        // An account of that name in a domain keeps its own secret.
        let other = "function Get-ItemProperty { [pscustomobject]@{ AutoAdminLogon = '1'; DefaultUserName = 'ogretmen'; DefaultDomainName = 'OKUL' } }";
        assert_eq!(switched(PASSWORD, 0, "yeni-parola", other).await, "account");
    }

    /// PowerShell hands a plain `$null` to .NET as an empty word, and the store
    /// would keep that instead of taking the secret away: seen on a board.
    #[tokio::test]
    async fn switching_off_takes_the_secret_away() {
        let script = format!(
            "function Set-ItemProperty {{}}\nfunction Remove-ItemProperty {{}}\n\
             Add-Type -TypeDefinition 'public static class TahtaPilotSecret {{ public static string Said; \
             public static void Keep(string name, string value) {{ Said = value == null ? \"gone\" : \"kept\"; }} }}'\n\
             {KEEP}\nClear-Auto\n[TahtaPilotSecret]::Said"
        );
        assert_eq!(shell::run(&script, WITHIN).await.unwrap(), "gone");
    }

    /// Every script is read by this computer's PowerShell, and one that looks
    /// for an account finds none of that name: nothing is changed.
    #[tokio::test]
    async fn the_scripts_run_on_this_computer() {
        for script in [NEW, PASSWORD, NAME, ADMIN, LOCK, DELETE, AUTO_ON, AUTO_OFF] {
            let script = format!("{FIND}\n{KEEP}\n{script}");
            let parse = "[void][scriptblock]::Create($env:TP_SCRIPT)";
            let values = [("TP_SCRIPT", script.as_str())];
            shell::run_with(parse, &values, WITHIN).await.unwrap();
        }
        let compiled = format!("{SECRET}\n[TahtaPilotSecret]::Check('tp-sinama-yok', 'x')");
        let why = shell::run(&compiled, WITHIN).await.unwrap();
        assert_eq!(why, "1326", "no such account is Windows' 'wrong password'");
        let with = json!({ "user": "tp-sinama-yok", "name": "Yok" });
        assert_eq!(answer("name", &with).await.unwrap_err().code, "yok");
        // The longest command line, with the store compiled in: still no account.
        let with = json!({ "user": "tp-sinama-yok", "password": "x" });
        assert_eq!(answer("auto", &with).await.unwrap_err().code, "yok");
    }
}
