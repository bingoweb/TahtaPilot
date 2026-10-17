using Avalonia.Controls;
using Avalonia.Interactivity;

namespace TahtaPilot.Desktop.Views;

public partial class ScoreboardWindow : Window
{
    public ScoreboardWindow()
    {
        InitializeComponent();
    }

    private void Close_OnClick(object? sender, RoutedEventArgs e) => Close();
}
