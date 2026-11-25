using System.ComponentModel;
using System.IO;
using System.Text.Json;

namespace NicolajLauncher;

public enum Store { Steam, Epic, Riot, Custom }

public class Game : INotifyPropertyChanged
{
    public string Id { get; init; } = "";
    public string Name { get; init; } = "";
    public Store Store { get; init; }
    /// <summary>URI (steam://, com.epicgames.launcher://) oder Pfad zu einer .exe</summary>
    public string Target { get; init; } = "";
    public string? Args { get; init; }
    public string? Cover { get; init; }
    public string Initial => Name.Length > 0 ? Name[..1].ToUpperInvariant() : "?";
    public string StoreLabel => Store switch { Store.Steam => "STEAM", Store.Epic => "EPIC", Store.Riot => "RIOT", _ => "EIGENE" };

    bool _fav;
    public bool Favorite { get => _fav; set { _fav = value; Raise(nameof(Favorite)); Raise(nameof(Star)); } }
    public string Star => _fav ? "★" : "☆";

    DateTime? _last;
    public DateTime? LastPlayed { get => _last; set { _last = value; Raise(nameof(LastPlayed)); Raise(nameof(LastText)); } }
    public string LastText => _last is { } d ? "Zuletzt " + d.ToString("dd.MM.yyyy") : "Noch nie gespielt";

    public event PropertyChangedEventHandler? PropertyChanged;
    void Raise(string n) => PropertyChanged?.Invoke(this, new(n));
}

public class CustomGame { public string Name { get; set; } = ""; public string Exe { get; set; } = ""; }

public class Settings
{
    public HashSet<string> Favorites { get; set; } = new();
    public Dictionary<string, DateTime> LastPlayed { get; set; } = new();
    public List<CustomGame> Custom { get; set; } = new();

    static string PathFile => System.IO.Path.Combine(
        Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "NicolajLauncher", "settings.json");

    public static Settings Load()
    {
        try { return JsonSerializer.Deserialize<Settings>(File.ReadAllText(PathFile)) ?? new(); }
        catch { return new(); }
    }
    public void Save()
    {
        try
        {
            Directory.CreateDirectory(System.IO.Path.GetDirectoryName(PathFile)!);
            File.WriteAllText(PathFile, JsonSerializer.Serialize(this, new JsonSerializerOptions { WriteIndented = true }));
        }
        catch { }
    }
}
