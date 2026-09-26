using Avalonia.Controls;
using Avalonia.Interactivity;

namespace TahtaPilot.Desktop.Views;

public partial class AttentionWindow : Window
{
    public AttentionWindow()
    {
        InitializeComponent();
    }

    public AttentionWindow(string message) : this()
    {
        AttentionText.Text = string.IsNullOrWhiteSpace(message)
            ? "BANA BAKIN"
            : message.Trim().ToUpperInvariant();
    }

    private void Close_OnClick(object? sender, RoutedEventArgs e) => Close();
}

