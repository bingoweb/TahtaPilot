using Avalonia.Controls;
using Avalonia.Interactivity;

namespace TahtaPilot.Desktop.Views;

public partial class PairingWindow : Window
{
    public PairingWindow()
    {
        InitializeComponent();
    }

    private void Close_OnClick(object? sender, RoutedEventArgs e) => Close();
}
