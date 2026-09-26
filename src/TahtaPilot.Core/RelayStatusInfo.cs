namespace TahtaPilot.Core;

public sealed record RelayStatusInfo(
    bool Enabled,
    bool Connected,
    string? PublicBaseUrl,
    string? RoomId,
    string? LastError);

