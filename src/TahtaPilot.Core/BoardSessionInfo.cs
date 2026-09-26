namespace TahtaPilot.Core;

public sealed record BoardSessionInfo(
    string SessionId,
    string PairingCode,
    string SchoolName,
    string BoardName,
    DateTimeOffset ExpiresAtUtc);

