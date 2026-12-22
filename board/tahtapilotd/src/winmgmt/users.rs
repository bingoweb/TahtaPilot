//! The accounts of a Windows board (ADR 0031): new ones, passwords, rights,
//! closing and deleting. There is always one left that may manage the board.
//! What the page writes goes to PowerShell in the environment, never in the
//! script.

use std::time::Duration;

use serde_json::Value;

use super::{Answer, Failure, cache, shell};

const WITHIN: Duration = Duration::from_secs(90);
/// A profile of years on a slow disk takes its time.
const DELETING: Duration = Duration::from_mins(10);
/// The codes the scripts throw, as the page words them.
const CODES: [&str; 8] = [
    "yok",
    "hesap-var",
    "son-yonetici",
    "acilis-hesabi",
    "acilis-parolasi",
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
    let done = shell::run_with(&format!("{FIND}\n{script}"), &values, within).await;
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
$auto = [bool]($one -and $key -and $key.AutoAdminLogon -eq '1' -and (([string]$key.DefaultUserName) -split '\\')[-1] -eq $one.Name)
function Need-Account { if (-not $one -or $one.SID.Value -match '-50[134]$') { throw 'TP:yok' } }
function Need-Manager {
  if ($managers -notcontains $one.SID.Value) { return }
  $others = @(Get-LocalUser | Where-Object { $_.Enabled -and $_.SID.Value -ne $one.SID.Value -and $managers -contains $_.SID.Value })
  if ($others.Count -eq 0) { throw 'TP:son-yonetici' }
}
function Need-NotAuto { if ($auto) { throw 'TP:acilis-hesabi' } }
function Get-Secret {
  $secret = New-Object System.Security.SecureString
  foreach ($letter in $env:TP_SECRET.ToCharArray()) { $secret.AppendChar($letter) }
  $secret
}
function Save-AutoPassword { [Microsoft.Win32.Registry]::SetValue('HKEY_LOCAL_MACHINE\' + $winlogon, 'DefaultPassword', $env:TP_SECRET) }
";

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

/// The account that opens by itself has its password kept by Windows. Where
/// that is in the registry it is changed there too; where it is in the secret
/// store the password is left alone: the board would stop at the login screen.
const PASSWORD: &str = r"
Need-Account
if ($auto -and $null -eq $key.DefaultPassword) { throw 'TP:acilis-parolasi' }
Set-LocalUser -SID $one.SID -Password (Get-Secret)
if ($auto) { Save-AutoPassword }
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
function Person($n, $sid) { [pscustomobject]@{ Name = $n; Enabled = $true; SID = [pscustomobject]@{ Value = $sid } } }
$all = @((Person 'yonetici' 'S-1-5-21-1-1001'), (Person 'acilis' 'S-1-5-21-1-1002'), (Person 'ogretmen' 'S-1-5-21-1-1003'))
function Get-LocalUser { $all }
function Get-LocalGroupMember { $all[0] }
function Get-ItemProperty { [pscustomobject]@{ AutoAdminLogon = '1'; DefaultUserName = 'PC\acilis'; DefaultPassword = $(if ($env:TP_KEPT) { 'eski' }) } }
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

    /// What the request's script did in that computer, or the code it threw.
    async fn in_the_world(what: &str, with: Value, extra: &[(&str, &str)]) -> String {
        let (script, values) = asked(what, &with).unwrap();
        let mut values: Vec<(&str, &str)> = values.iter().map(|(n, v)| (*n, v.as_str())).collect();
        values.extend_from_slice(extra);
        // The registry is written past PowerShell's commands: replaced too.
        let script = format!(
            "{WORLD}\n{FIND}\nfunction Save-AutoPassword {{ $script:did += 'auto' }}\n{script}\n$did -join ' '"
        );
        match shell::run_with(&script, &values, WITHIN).await {
            Ok(did) => did,
            Err(e) => told(e).code.to_owned(),
        }
    }

    #[tokio::test]
    async fn nobody_is_locked_out_of_the_board() {
        let of = |user: &str| json!({ "user": user, "on": true, "files": true, "password": "yeni-parola" });
        let off = |user: &str| json!({ "user": user, "on": false });
        let kept: &[(&str, &str)] = &[("TP_KEPT", "1")];
        let loaded: &[(&str, &str)] = &[("TP_LOADED", "1")];
        let stuck: &[(&str, &str)] = &[("TP_STUCK", "1")];
        for (what, with, extra, said) in [
            ("lock", of("yonetici"), &[][..], "son-yonetici"),
            ("delete", of("yonetici"), &[], "son-yonetici"),
            ("admin", off("yonetici"), &[], "son-yonetici"),
            ("lock", of("acilis"), &[], "acilis-hesabi"),
            ("delete", of("acilis"), &[], "acilis-hesabi"),
            ("password", of("acilis"), &[], "acilis-parolasi"),
            ("password", of("acilis"), kept, "set auto"),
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

    /// Every script is read by this computer's PowerShell, and one that looks
    /// for an account finds none of that name: nothing is changed.
    #[tokio::test]
    async fn the_scripts_run_on_this_computer() {
        for script in [NEW, PASSWORD, NAME, ADMIN, LOCK, DELETE] {
            let script = format!("{FIND}\n{script}");
            let parse = "[void][scriptblock]::Create($env:TP_SCRIPT)";
            let values = [("TP_SCRIPT", script.as_str())];
            shell::run_with(parse, &values, WITHIN).await.unwrap();
        }
        let with = json!({ "user": "tp-sinama-yok", "name": "Yok" });
        assert_eq!(answer("name", &with).await.unwrap_err().code, "yok");
    }
}
