namespace TahtaPilot.Gateway;

public sealed class RelayOptions
{
    public const string SectionName = "Relay";

    public string? BaseUrl { get; set; }

    public bool IsEnabled => !string.IsNullOrWhiteSpace(BaseUrl);
}

