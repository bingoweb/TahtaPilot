using System;
using System.Net.Http;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Microsoft.AspNetCore.SignalR.Client;
using System.Net.Http.Json;
using System.Threading;
using System.Threading.Tasks;
using System.Text.Json;
using System.Globalization;
using Avalonia.Media.Imaging;
using Avalonia.Threading;
using QRCoder;
using TahtaPilot.Core;

namespace TahtaPilot.Desktop.ViewModels;

public partial class MainViewModel : ViewModelBase, IAsyncDisposable
{
    private readonly HttpClient _httpClient = new() { BaseAddress = new Uri("http://127.0.0.1:7147") };
    private HubConnection? _connection;
    private static readonly JsonSerializerOptions JsonOptions = new(JsonSerializerDefaults.Web);

    public event Action<SharedContentInfo>? SharedContentRequested;
    public event Action<string>? AttentionRequested;
    public event Action<TimeSpan>? TimerRequested;
    public event Action? ScoreboardRequested;

    [ObservableProperty]
    private string _statusText = "Hazır";

    [ObservableProperty]
    private string _activeScene = "Ders";

    [ObservableProperty]
    private string _connectionText = "Gateway bekleniyor";

    [ObservableProperty]
    private string _pairingCode = "------";

    [ObservableProperty]
    private string _pairingUrl = "Yerel ağ adresi hazırlanıyor";

    [ObservableProperty]
    private string _pairingExpiresText = "Oturum hazırlanıyor";

    [ObservableProperty]
    private Bitmap? _pairingQrImage;

    [ObservableProperty]
    private int _blueScore;

    [ObservableProperty]
    private int _greenScore;

    public string SchoolName => SessionDefaults.SchoolName;
    public string ProductName => "TahtaPilot";
    public string ProductSubtitle => "Şahin Sevin İlkokulu Akıllı Sınıf Sistemi";
    public string BoardName => SessionDefaults.BoardName;
    public string LocalGateway => "http://127.0.0.1:7147";
    public string TeacherName => "Taylan Öğretmen";

    public async Task InitializeRemoteAsync(CancellationToken cancellationToken = default)
    {
        for (var attempt = 1; attempt <= 8 && !cancellationToken.IsCancellationRequested; attempt++)
        {
            try
            {
                var session = await _httpClient.GetFromJsonAsync<BoardSessionInfo>("/api/board/session", cancellationToken);
                if (session is null)
                {
                    throw new InvalidOperationException("Gateway oturum bilgisi döndürmedi.");
                }

                var relay = await _httpClient.GetFromJsonAsync<RelayStatusInfo>("/api/board/relay", cancellationToken);

                _connection = new HubConnectionBuilder()
                    .WithUrl($"{LocalGateway}/hubs/board")
                    .WithAutomaticReconnect()
                    .Build();

                _connection.On<RemoteCommand>("command", command =>
                    Dispatcher.UIThread.Post(() => ApplyRemoteCommand(command)));

                await _connection.StartAsync(cancellationToken);
                await _connection.InvokeAsync("JoinSession", session.SessionId, cancellationToken);

                Dispatcher.UIThread.Post(() =>
                {
                    PairingCode = session.PairingCode;
                    PairingUrl = relay is { Enabled: true, PublicBaseUrl: not null }
                        ? $"{relay.PublicBaseUrl.TrimEnd('/')}/?relay={Uri.EscapeDataString(session.SessionId)}"
                        : BuildPairingUrl(session.SessionId);
                    PairingExpiresText = $"Kod {session.ExpiresAtUtc.ToLocalTime():HH:mm} saatine kadar geçerli";
                    PairingQrImage?.Dispose();
                    PairingQrImage = CreateQrBitmap(PairingUrl);
                    ConnectionText = "Telefon bağlantısı hazır";
                    StatusText = "Uzaktan kumanda kanalı hazır";
                });
                return;
            }
            catch when (attempt < 8)
            {
                Dispatcher.UIThread.Post(() => ConnectionText = $"Gateway bekleniyor · {attempt}/8");
                await Task.Delay(TimeSpan.FromSeconds(2), cancellationToken);
            }
            catch (Exception ex)
            {
                Dispatcher.UIThread.Post(() =>
                {
                    ConnectionText = "Gateway bağlantısı kurulamadı";
                    StatusText = ex.Message;
                });
            }
        }
    }

    public void ApplyRemoteCommand(RemoteCommand command)
    {
        StatusText = command.Type switch
        {
            "attention" => command.Payload ?? "Dikkat modu etkin",
            "timer" => $"Sayaç: {command.Payload ?? "başlat"}",
            "pick" => "Telefon öğrenci seçiciyi açtı",
            "score" => "Telefon takım puanlarını açtı",
            "score-change" => "Takım puanı güncellendi",
            "score-reset" => "Takım puanları sıfırlandı",
            "spotlight" => "Spotlight kontrolü etkin",
            "share" => "Telefondan içerik gönderimi istendi",
            "share-content" => "Paylaşılan içerik açılıyor",
            "share-link" => "Paylaşılan bağlantı açılıyor",
            _ => $"Uzaktan komut: {command.Type}",
        };

        if (command.Type == "attention")
        {
            ActiveScene = "Dikkat";
            AttentionRequested?.Invoke(string.IsNullOrWhiteSpace(command.Payload) ? "Bana bakın" : command.Payload);
        }
        else if (command.Type == "timer")
        {
            TimerRequested?.Invoke(ParseTimer(command.Payload));
        }
        else if (command.Type == "score")
        {
            ScoreboardRequested?.Invoke();
        }
        else if (command.Type == "score-change")
        {
            ApplyScoreChange(command.Payload);
            ScoreboardRequested?.Invoke();
        }
        else if (command.Type == "score-reset")
        {
            ResetScores();
            ScoreboardRequested?.Invoke();
        }

        if (command.Type == "share-content" && command.Payload is not null)
        {
            try
            {
                var info = JsonSerializer.Deserialize<SharedContentInfo>(command.Payload, JsonOptions);
                if (info is not null && IsTrustedLocalShare(info))
                {
                    SharedContentRequested?.Invoke(info);
                }
            }
            catch (JsonException)
            {
                StatusText = "Paylaşım bilgisi okunamadı";
            }
        }
        else if (command.Type == "share-link" && IsSafeHttpUrl(command.Payload, out var safeUrl))
        {
            SharedContentRequested?.Invoke(new SharedContentInfo(
                "link",
                Guid.NewGuid().ToString("N"),
                safeUrl.Host,
                null,
                safeUrl.AbsoluteUri,
                DateTimeOffset.UtcNow.AddMinutes(10)));
        }
    }

    [RelayCommand]
    private void SelectScene(string scene)
    {
        ActiveScene = scene;
        StatusText = $"{scene} sahnesi hazır";
    }

    [RelayCommand]
    private void RunQuickAction(string action)
    {
        StatusText = action switch
        {
            "timer" => "Sayaç açılmaya hazır",
            "pick" => "Öğrenci seçici hazır",
            "attention" => "Dikkat modu hazır",
            "score" => "Takım puanları hazır",
            "share" => "Tahtaya gönder alanı hazır",
            "pair" => "Telefon eşleştirme hazırlanıyor",
            _ => "Hazır",
        };

        if (action == "attention")
        {
            ActiveScene = "Dikkat";
            AttentionRequested?.Invoke("Bana bakın");
        }
        else if (action == "timer")
        {
            TimerRequested?.Invoke(TimeSpan.FromMinutes(5));
        }
        else if (action == "score")
        {
            ScoreboardRequested?.Invoke();
        }
    }

    [RelayCommand]
    private void ChangeScore(string command)
    {
        ApplyScoreChange(command);
    }

    [RelayCommand]
    private void ResetScores()
    {
        BlueScore = 0;
        GreenScore = 0;
        StatusText = "Takım puanları sıfırlandı";
    }

    public async ValueTask DisposeAsync()
    {
        if (_connection is not null)
        {
            await _connection.DisposeAsync();
        }

        _httpClient.Dispose();
        PairingQrImage?.Dispose();
    }

    private static Bitmap CreateQrBitmap(string value)
    {
        var pngBytes = PngByteQRCodeHelper.GetQRCode(value, QRCodeGenerator.ECCLevel.Q, 12);
        return new Bitmap(new MemoryStream(pngBytes));
    }

    private static string BuildPairingUrl(string sessionId)
    {
        var address = NetworkInterface.GetAllNetworkInterfaces()
            .Where(nic => nic.OperationalStatus == OperationalStatus.Up)
            .Where(nic => nic.NetworkInterfaceType is not NetworkInterfaceType.Loopback and not NetworkInterfaceType.Tunnel)
            .SelectMany(nic => nic.GetIPProperties().UnicastAddresses)
            .Select(entry => entry.Address)
            .FirstOrDefault(address => address.AddressFamily == AddressFamily.InterNetwork && !IPAddress.IsLoopback(address));

        var host = address?.ToString() ?? "127.0.0.1";
        return $"http://{host}:7147/?session={Uri.EscapeDataString(sessionId)}";
    }

    private static bool IsTrustedLocalShare(SharedContentInfo info)
    {
        return (info.Kind == "image" || info.Kind == "pdf") &&
               Uri.TryCreate(info.Url, UriKind.Absolute, out var uri) &&
               uri.Scheme == Uri.UriSchemeHttp &&
               uri.Host == "127.0.0.1" &&
               uri.Port == 7147 &&
               uri.AbsolutePath.StartsWith("/share/", StringComparison.Ordinal);
    }

    private static bool IsSafeHttpUrl(string? value, out Uri uri)
    {
        if (Uri.TryCreate(value, UriKind.Absolute, out var candidate) &&
            (candidate.Scheme == Uri.UriSchemeHttp || candidate.Scheme == Uri.UriSchemeHttps))
        {
            uri = candidate;
            return true;
        }

        uri = null!;
        return false;
    }

    private static TimeSpan ParseTimer(string? payload)
    {
        if (!string.IsNullOrWhiteSpace(payload) &&
            TimeSpan.TryParseExact(payload, @"mm\:ss", CultureInfo.InvariantCulture, out var parsed) &&
            parsed > TimeSpan.Zero && parsed <= TimeSpan.FromHours(2))
        {
            return parsed;
        }

        return TimeSpan.FromMinutes(5);
    }

    private void ApplyScoreChange(string? command)
    {
        if (string.IsNullOrWhiteSpace(command))
        {
            return;
        }

        var parts = command.Split(':', 2, StringSplitOptions.TrimEntries);
        if (parts.Length != 2 || !int.TryParse(parts[1], NumberStyles.Integer, CultureInfo.InvariantCulture, out var delta))
        {
            return;
        }

        delta = Math.Clamp(delta, -10, 10);
        if (parts[0].Equals("blue", StringComparison.OrdinalIgnoreCase))
        {
            BlueScore = Math.Clamp(BlueScore + delta, 0, 999);
            StatusText = $"Mavi Takım: {BlueScore}";
        }
        else if (parts[0].Equals("green", StringComparison.OrdinalIgnoreCase))
        {
            GreenScore = Math.Clamp(GreenScore + delta, 0, 999);
            StatusText = $"Yeşil Takım: {GreenScore}";
        }
    }
}

