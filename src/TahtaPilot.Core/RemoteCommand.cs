namespace TahtaPilot.Core;

public sealed record RemoteCommand(
    string Type,
    string? Payload = null,
    DateTimeOffset? SentAtUtc = null);

