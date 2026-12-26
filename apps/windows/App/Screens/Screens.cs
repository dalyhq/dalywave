using DalyWave.Ui;
using Microsoft.UI.Xaml;

namespace DalyWave;

/// <summary>Какой экран у какого места</summary>
static class Screens {
    public static UIElement Root(Tab tab) => tab.Kind switch {
        TabKind.Library => LibraryScreens.Root(), TabKind.Friends => FriendScreens.Root(), TabKind.Search => SearchScreens.Root(),
        TabKind.Playlist => tab.Id == "liked" ? MusicScreens.Liked() : PlaylistScreens.Playlist(tab.Id ?? ""), _ => HomeScreen.Make(),
    };
    public static UIElement Of(Route r) => r switch {
        Route.Album x => MusicScreens.Album(x.Id), Route.Artist x => MusicScreens.Artist(x.Id), Route.Playlist x => PlaylistScreens.Playlist(x.Id), Route.Folder x => LibraryScreens.FolderScreen(x.Id),
        Route.Friend x => FriendScreens.Friend(x.Id), Route.Chart x => MusicScreens.Chart(x.Id), Route.Describe x => SearchScreens.Describe(x.Text), Route.Rewind x => RewindScreen.Make(x.Year),
        Route.JoinPlaylist x => InviteScreens.Playlist(x.Code), Route.AddFriend x => InviteScreens.Friend(x.Code), Route.Jam x => InviteScreens.Jam(x.Code), Route.Page x => SettingsScreens.Of(x.Which),
        Route.Liked => MusicScreens.Liked(), Route.Recent => MusicScreens.Recent(), Route.Reserve => MusicScreens.Reserve(), Route.Soon => MusicScreens.SoonAll(), Route.History => MeScreens.History(), Route.Taste => MeScreens.Taste(), Route.Notifications => MeScreens.Notifications(),
        Route.Settings => SettingsScreens.Root(), Route.Imports => ImportScreen.Make(null), Route.Import x => ImportScreen.Make(x.Id), Route.Discover => DiscoverScreen.Make(), _ => EmptyView(Ic.info, L("common.notFound")),
    };
}
