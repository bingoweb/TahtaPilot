using Avalonia.Controls;
using Avalonia.Interactivity;

namespace TahtaPilot.Desktop.Views;

public partial class MainWindow : Window
{
    public MainWindow()
    {
        InitializeComponent();
    }

    private async void Pair_OnClick(object? sender, RoutedEventArgs e)
    {
        var pairingWindow = new PairingWindow
        {
            DataContext = DataContext,
        };

        await pairingWindow.ShowDialog(this);
    }
}
