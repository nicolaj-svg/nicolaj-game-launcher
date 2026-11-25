using System.IO;
using System.Text.Json;
using System.Text.RegularExpressions;
using Microsoft.Win32;

namespace NicolajLauncher;

public static class Scanners
{
    public static List<Game> All(Settings s)
    {
        var list = new List<Game>();
        try { list.AddRange(Steam()); } catch { }
        try { list.AddRange(Epic()); } catch { }
        try { list.AddRange(Riot()); } catch { }
        foreach (var c in s.Custom)
            list.Add(new Game { Id = "custom:" + c.Exe, Name = c.Name, Store = Store.Custom, Target = c.Exe });
        return list.GroupBy(g => g.Id).Select(x => x.First()).OrderBy(g => g.Name, StringComparer.CurrentCultureIgnoreCase).ToList();
    }

    // ---------- Steam ----------
    static IEnumerable<Game> Steam()
    {
        var root = Registry.GetValue(@"HKEY_CURRENT_USER\Software\Valve\Steam", "SteamPath", null) as string;
        if (root == null) yield break;
        var libs = new List<string> { Path.Combine(root, "steamapps") };
        var vdf = Path.Combine(root, "steamapps", "libraryfolders.vdf");
        if (File.Exists(vdf))
            foreach (Match m in Regex.Matches(File.ReadAllText(vdf), "\"path\"\\s+\"([^\"]+)\""))
                libs.Add(Path.Combine(m.Groups[1].Value.Replace(@"\\", @"\"), "steamapps"));

        var seen = new HashSet<string>();
        var cache = Path.Combine(root, "appcache", "librarycache");
        foreach (var lib in libs.Select(l => Path.GetFullPath(l).TrimEnd('\\', '/')).Distinct(StringComparer.OrdinalIgnoreCase).Where(Directory.Exists))
            foreach (var f in Directory.GetFiles(lib, "appmanifest_*.acf"))
            {
                var t = File.ReadAllText(f);
                var id = Regex.Match(t, "\"appid\"\\s+\"(\\d+)\"").Groups[1].Value;
                var name = Regex.Match(t, "\"name\"\\s+\"([^\"]+)\"").Groups[1].Value;
                if (id == "" || name == "" || id == "228980" || name.StartsWith("Steamworks") || name.StartsWith("Proton") || name.StartsWith("Steam Linux")) continue;
                if (!seen.Add(id)) continue;
                var covers = new List<string>();
                try
                {
                    var local = Directory.Exists(cache)
                        ? Directory.EnumerateFiles(cache, "*library_600x900*", SearchOption.AllDirectories)
                              .FirstOrDefault(x => Path.GetFileName(x).StartsWith(id + "_") || Path.GetFileName(Path.GetDirectoryName(x)!) == id
                                  || Path.GetFileName(Path.GetDirectoryName(Path.GetDirectoryName(x)!)!) == id)
                        : null;
                    if (local != null) covers.Add(local);
                }
                catch { }
                var cdn = $"https://cdn.cloudflare.steamstatic.com/steam/apps/{id}/";
                covers.Add(cdn + "library_600x900.jpg");
                covers.Add(cdn + "library_600x900_2x.jpg");
                covers.Add(cdn + "header.jpg");
                yield return new Game
                {
                    Id = "steam:" + id, Name = name, Store = Store.Steam,
                    Target = "steam://rungameid/" + id, Covers = covers
                };
            }
    }

    // ---------- Epic ----------
    static IEnumerable<Game> Epic()
    {
        var dir = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData),
            "Epic", "EpicGamesLauncher", "Data", "Manifests");
        if (!Directory.Exists(dir)) yield break;
        foreach (var f in Directory.GetFiles(dir, "*.item"))
        {
            JsonElement j;
            try { j = JsonDocument.Parse(File.ReadAllText(f)).RootElement; } catch { continue; }
            string P(string n) => j.TryGetProperty(n, out var v) ? v.GetString() ?? "" : "";
            var name = P("DisplayName"); var app = P("AppName");
            if (name == "" || app == "") continue;
            var uri = $"com.epicgames.launcher://apps/{P("CatalogNamespace")}%3A{P("CatalogItemId")}%3A{app}?action=launch&silent=true";
            yield return new Game { Id = "epic:" + app, Name = name, Store = Store.Epic, Target = uri };
        }
    }

    // ---------- Riot ----------
    static IEnumerable<Game> Riot()
    {
        var pd = Environment.GetFolderPath(Environment.SpecialFolder.CommonApplicationData);
        var inst = Path.Combine(pd, "Riot Games", "RiotClientInstalls.json");
        if (!File.Exists(inst)) yield break;
        var client = JsonDocument.Parse(File.ReadAllText(inst)).RootElement
            .TryGetProperty("rc_default", out var v) ? v.GetString() : null;
        if (client == null || !File.Exists(client)) yield break;

        var products = new (string id, string name)[]
        {
            ("valorant", "VALORANT"), ("league_of_legends", "League of Legends"), ("bacon", "Legends of Runeterra")
        };
        foreach (var (id, name) in products)
            if (Directory.Exists(Path.Combine(pd, "Riot Games", "Metadata", id + ".live")))
                yield return new Game
                {
                    Id = "riot:" + id, Name = name, Store = Store.Riot, Target = client,
                    Args = $"--launch-product={id} --launch-patchline=live"
                };
    }
}
