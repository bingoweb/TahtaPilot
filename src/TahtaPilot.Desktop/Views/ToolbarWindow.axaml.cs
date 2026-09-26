using System;
using Avalonia;
using Avalonia.Controls;
using Avalonia.Interactivity;

namespace TahtaPilot.Desktop.Views;

public partial class ToolbarWindow : Window
{
    public event EventHandler? OpenPanelRequested;

    public ToolbarWindow()
    {
        InitializeComponent();
        Opened += (_, _) => PlaceAtRightEdge();
    }

    private void OpenPanel_OnClick(object? sender, RoutedEventArgs e) =>
        OpenPanelRequested?.Invoke(this, EventArgs.Empty);

    private void PlaceAtRightEdge()
    {
        var screen = Screens.Primary;
        if (screen is null)
        {
            return;
        }

        var area = screen.WorkingArea;
        var scale = screen.Scaling;
        Position = new PixelPoint(
            area.Right - (int)(Width * scale) - 24,
            area.Y + Math.Max(24, (area.Height - (int)(Height * scale)) / 2));
    }
}
