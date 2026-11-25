using System.ComponentModel;
using System.Diagnostics;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Data;
using Microsoft.Win32;

namespace NicolajLauncher;

public partial class MainWindow : Window
{
    readonly Settings _s = Settings.Load();
    List<Game> _games = new();
    ICollectionView? _view;
    string _filter = "all";

    public MainWindow()
    {
        InitializeComponent();
        Loaded += (_, _) => Rescan();
    }

    void Rescan()
    {
        _games = Scanners.All(_s);
        foreach (var g in _games)
        {
            g.Favorite = _s.Favorites.Contains(g.Id);
            if (_s.LastPlayed.TryGetValue(g.Id, out var d)) g.LastPlayed = d;
        }
        _view = CollectionViewSource.GetDefaultView(_games);
        _view.Filter = Match;
        List.ItemsSource = _view;
        Refresh();
    }

    bool Match(object o)
    {
        var g = (Game)o;
        var ok = _filter switch
        {
            "all" => true,
            "fav" => g.Favorite,
            var k => g.Store.ToString() == k
        };
        var q = Search.Text.Trim();
        return ok && (q == "" || g.Name.Contains(q, StringComparison.CurrentCultureIgnoreCase));
    }

    void Refresh()
    {
        _view?.Refresh();
        var n = _view?.Cast<object>().Count() ?? 0;
        Count.Text = n == 1 ? "1 Spiel" : $"{n} Spiele";
        Empty.Visibility = n == 0 ? Visibility.Visible : Visibility.Collapsed;
    }

    void Nav_Checked(object sender, RoutedEventArgs e)
    {
        if (PageTitle == null) return;
        var rb = (RadioButton)sender;
        _filter = (string)rb.Tag;
        PageTitle.Text = _filter == "all" ? "Alle Spiele" : _filter == "fav" ? "Favoriten" : ((string)rb.Content);
        Refresh();
    }

    void Search_TextChanged(object sender, TextChangedEventArgs e)
    {
        Hint.Visibility = Search.Text == "" ? Visibility.Visible : Visibility.Collapsed;
        Refresh();
    }

    void Play_Click(object sender, RoutedEventArgs e)
    {
        var g = (Game)((Button)sender).Tag;
        try
        {
            var psi = new ProcessStartInfo(g.Target) { UseShellExecute = true };
            if (g.Args != null) psi.Arguments = g.Args;
            if (g.Store == Store.Custom) psi.WorkingDirectory = System.IO.Path.GetDirectoryName(g.Target) ?? "";
            Process.Start(psi);
            g.LastPlayed = DateTime.Now;
            _s.LastPlayed[g.Id] = DateTime.Now;
            _s.Save();
        }
        catch (Exception ex) { MessageBox.Show(ex.Message, "Start fehlgeschlagen", MessageBoxButton.OK, MessageBoxImage.Warning); }
    }

    void Fav_Click(object sender, RoutedEventArgs e)
    {
        var g = (Game)((Button)sender).Tag;
        g.Favorite = !g.Favorite;
        if (g.Favorite) _s.Favorites.Add(g.Id); else _s.Favorites.Remove(g.Id);
        _s.Save();
        if (_filter == "fav") Refresh();
    }

    void Img_Failed(object sender, ExceptionRoutedEventArgs e)
    {
        if (((FrameworkElement)sender).DataContext is Game g) g.NextCover();
    }

    void Rescan_Click(object sender, RoutedEventArgs e) => Rescan();

    void AddGame_Click(object sender, RoutedEventArgs e)
    {
        var dlg = new OpenFileDialog { Filter = "Programme (*.exe)|*.exe", Title = "Spiel auswählen" };
        if (dlg.ShowDialog() != true) return;
        _s.Custom.Add(new CustomGame { Name = System.IO.Path.GetFileNameWithoutExtension(dlg.FileName), Exe = dlg.FileName });
        _s.Save();
        Rescan();
    }
}
