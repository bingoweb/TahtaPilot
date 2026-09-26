using System;
using System.IO;
using System.Net.Http;
using System.Threading.Tasks;
using Avalonia.Controls;
using Avalonia.Interactivity;
using Avalonia.Media.Imaging;
using TahtaPilot.Core;

namespace TahtaPilot.Desktop.Views;

public partial class SharedContentWindow : Window
{
    private static readonly HttpClient HttpClient = new();
    private SharedContentInfo? _info;
    private Bitmap? _bitmap;

    public SharedContentWindow()
    {
        InitializeComponent();
    }

    public SharedContentWindow(SharedContentInfo info) : this()
    {
        _info = info;
        ContentTitle.Text = info.DisplayName;
        Opened += async (_, _) => await LoadImageAsync();
        Closed += (_, _) => _bitmap?.Dispose();
    }

    private async Task LoadImageAsync()
    {
        if (_info is null)
        {
            return;
        }

        try
        {
            var bytes = await HttpClient.GetByteArrayAsync(_info.Url);
            _bitmap = new Bitmap(new MemoryStream(bytes));
            SharedImage.Source = _bitmap;
            LoadStatus.IsVisible = false;
        }
        catch (Exception)
        {
            LoadStatus.Text = "Görsel yüklenemedi";
        }
    }

    private void Close_OnClick(object? sender, RoutedEventArgs e) => Close();
}
