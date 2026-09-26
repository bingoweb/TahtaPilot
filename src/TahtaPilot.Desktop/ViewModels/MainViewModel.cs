using System;
using System.Net.Http;
using CommunityToolkit.Mvvm.ComponentModel;
using CommunityToolkit.Mvvm.Input;
using Microsoft.AspNetCore.SignalR.Client;
using System.Net.Http.Json;
using System.Threading;
using System.Threading.Tasks;
using Avalonia.Threading;
using TahtaPilot.Core;

namespace TahtaPilot.Desktop.ViewModels;

public partial class MainViewModel : ViewModelBase, IAsyncDisposable
{
    private readonly HttpClient _httpClient = new() { BaseAddress = new Uri("http://127.0.0.1:7147") };
    private HubConnection? _connection;

    [ObservableProperty]
    private string _statusText = "Hazır";

    [ObservableProperty]
    private string _activeScene = "Ders";

    [ObservableProperty]
    private string _connectionText = "Gateway bekleniyor";

    [ObservableProperty]
    private string _pairingCode = "------";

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
                var session = await _httpClient.GetFromJsonAsync<BoardSessionInfo>("/api/session", cancellationToken);
                if (session is null)
                {
                    throw new InvalidOperationException("Gateway oturum bilgisi döndürmedi.");
                }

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
            "spotlight" => "Spotlight kontrolü etkin",
            "share" => "Telefondan içerik gönderimi istendi",
            _ => $"Uzaktan komut: {command.Type}",
        };

        if (command.Type == "attention")
        {
            ActiveScene = "Dikkat";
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
    }

    public async ValueTask DisposeAsync()
    {
        if (_connection is not null)
        {
            await _connection.DisposeAsync();
        }

        _httpClient.Dispose();
    }
}

