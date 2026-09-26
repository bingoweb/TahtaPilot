namespace TahtaPilot.Core;

public sealed record SharedContentInfo(
    string Kind,
    string Id,
    string DisplayName,
    string? ContentType,
    string Url,
    DateTimeOffset ExpiresAtUtc);

