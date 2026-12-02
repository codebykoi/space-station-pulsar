using System.Text;

namespace Content.Server._Pulsar.Localizations;

public sealed class MapLocalizationSystem : EntitySystem
{
    [Dependency] private readonly MetaDataSystem _metaData = default!;

    public override void Initialize()
    {
        base.Initialize();
        SubscribeLocalEvent<MetaDataComponent, ComponentStartup>(OnMetaStartup);
    }

    private void OnMetaStartup(EntityUid uid, MetaDataComponent component, ComponentStartup args)
    {
        var proto = component.EntityPrototype;

        var name = component.EntityName;
        if (!string.IsNullOrEmpty(name) && (proto == null || !string.Equals(name, proto.Name, StringComparison.Ordinal)))
        {
            if (Loc.TryGetString($"map-name-{Fnv1a64Hex(name)}", out var locName))
                _metaData.SetEntityName(uid, locName, component, raiseEvents: false);
        }

        var desc = component.EntityDescription;
        if (!string.IsNullOrEmpty(desc) && (proto == null || !string.Equals(desc, proto.Description, StringComparison.Ordinal)))
        {
            if (Loc.TryGetString($"map-desc-{Fnv1a64Hex(desc)}", out var locDesc))
                _metaData.SetEntityDescription(uid, locDesc, component);
        }
    }

    private static string Fnv1a64Hex(string text)
    {
        var hash = 0xcbf29ce484222325UL;
        foreach (var b in Encoding.UTF8.GetBytes(text))
        {
            hash ^= b;
            hash *= 0x100000001b3UL;
        }
        return hash.ToString("x16");
    }
}
