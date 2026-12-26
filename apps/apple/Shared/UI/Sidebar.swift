import SwiftUI

/// Боковая панель iPad и Mac по макету: разделы, плейлисты с обложками и человек внизу.
struct Sidebar: View {
    static let width: CGFloat = 244
    #if os(macOS)
    static let mac = true
    #else
    static let mac = false
    #endif
    @Environment(AppModel.self) private var app

    var body: some View {
        VStack(alignment: .leading, spacing: 0) {
            #if os(macOS)
            // Здесь стоят кнопки окна; поиск — в поле сверху
            Color.clear.frame(height: 58)
            #else
            HStack(spacing: 10) {
                Mark().fill(Ink.text1).frame(width: 18, height: 18)
                Text("DalyWave").font(.onest(15, .semibold)).foregroundStyle(Ink.text1)
            }
            .padding(.horizontal, 12).frame(height: 56).accessibilityHidden(true)
            #endif
            item(.home, t("nav.home"), "house")
            item(.library, t("nav.library"), "books.vertical")
            item(.friends, t("friends.title"), "person.2", badge: app.friends.list.incoming.count)
            #if !os(macOS)
            item(.search, t("nav.search"), "magnifyingglass")
            #endif
            HStack(spacing: 0) {
                Text(t("pages.library.filter.playlists")).font(.onest(12, .medium)).foregroundStyle(Ink.text3).accessibilityAddTraits(.isHeader)
                Spacer(minLength: 0)
                Menu { LibraryAdd(); Divider(); LibrarySort() } label: { Image(systemName: "plus").font(.system(size: 13, weight: .medium)).foregroundStyle(Ink.text3).frame(width: 32, height: 28).contentShape(.rect) }
                    .menuStyle(.button).buttonStyle(.quiet).menuIndicator(.hidden).accessibilityLabel(t("pages.library.create"))
            }
            .padding(.leading, 12).padding(.trailing, 2).padding(.top, 14).padding(.bottom, Self.mac ? 2 : 4)
            ScrollView {
                LazyVStack(spacing: Self.mac ? 0 : 2) {
                    list(.playlist("liked"), t("nav.liked")) { LikedCover(size: 28, radius: 6) }
                    ForEach(app.library.tree) { node in
                        switch node {
                        case .list: item(node, inside: false)
                        case .folder(let f):
                            folder(f).contextMenu { FolderMenu(folder: f) }.libraryDrag(node)
                            if open(f) { ForEach(app.library.inside(f.id), id: \.id) { item(.list($0), inside: true) } }
                        }
                    }
                }
                .padding(.bottom, 12)
            }
            .scrollIndicators(.never)
            Button { app.router.go(.settings) } label: {
                HStack(spacing: 10) {
                    Avatar(name: app.user?.name ?? "", url: app.user?.avatarUrl, size: 28)
                    Text(app.user?.name ?? "").font(.onest(15)).foregroundStyle(Ink.text2).lineLimit(1)
                }
                .padding(.horizontal, 12).frame(maxWidth: .infinity, alignment: .leading).frame(height: 52).contentShape(.rect)
            }
            .buttonStyle(.quiet).accessibilityHint(t("pages.settings.title"))
        }
        .padding(.horizontal, 12).padding(.bottom, 2).frame(width: Self.width)
        .background(Ink.sheetSolid.opacity(0.92), in: .rect(cornerRadius: 18)).clipShape(.rect(cornerRadius: 18))
        .overlay { RoundedRectangle(cornerRadius: 18).strokeBorder(Ink.text1.opacity(0.12), lineWidth: 0.5).allowsHitTesting(false) }
        #if os(macOS)
        .background(WindowDrag())
        #endif
        .accessibilityElement(children: .contain).accessibilityLabel(t("nav.main"))
    }

    private func item(_ tab: Tab, _ title: String, _ symbol: String, badge: Int = 0) -> some View {
        let on = app.router.tab == tab
        return row(tab) {
            Image(systemName: on && tab != .search ? "\(symbol).fill" : symbol).font(.system(size: 17, weight: .medium)).frame(width: 24)
            Text(title).font(.onest(15, on ? .medium : .regular))
            Spacer(minLength: 0)
            if badge > 0 { Text("\(badge)").font(.onest(13, .medium)).foregroundStyle(Accent.of(app.player.now.wave.settings.mood)) }
        }
    }

    @ViewBuilder private func item(_ node: Library.Node, inside: Bool) -> some View {
        if case .list(let p) = node {
            list(.playlist(p.id), p.name) { PlaylistCover(playlist: p, size: 28, radius: 6) }.padding(.leading, inside ? 18 : 0)
                .contextMenu { PlaylistMenu(playlist: p) }.libraryDrag(node)
        }
    }
    /// Раскрыта ли папка — одно на все устройства.
    private func open(_ f: PlaylistFolder) -> Bool { !(app.library.folded[f.id] ?? f.collapsed) }
    private func folder(_ f: PlaylistFolder) -> some View {
        let open = open(f)
        return Button { withAnimation(.snappy(duration: 0.22)) { app.library.fold(f, open) } } label: {
            HStack(spacing: 12) {
                Image(systemName: open ? "folder" : "folder.fill").font(.system(size: 15)).frame(width: 28, height: 28)
                Text(f.title).font(.onest(15)).lineLimit(1)
                Spacer(minLength: 0)
                Image(systemName: "chevron.right").font(.system(size: 11, weight: .semibold)).foregroundStyle(Ink.text3).rotationEffect(.degrees(open ? 90 : 0))
            }
            .foregroundStyle(Ink.text2).padding(.horizontal, 12).frame(height: Self.mac ? 42 : 40).contentShape(.rect)
        }
        .buttonStyle(.quiet).accessibilityHint(t(open ? "folder.collapse" : "folder.expand"))
    }

    private func list(_ tab: Tab, _ title: String, @ViewBuilder _ cover: () -> some View) -> some View {
        let cover = cover()
        return row(tab, height: Self.mac ? 42 : 40) { cover; Text(title).font(.onest(15)).lineLimit(1); Spacer(minLength: 0) }
    }

    private func row(_ tab: Tab, height: CGFloat = mac ? 38 : 40, @ViewBuilder _ label: () -> some View) -> some View {
        let on = app.router.tab == tab, content = label()
        return Button { if on { app.router.paths[tab] = [] } else { app.router.tab = tab } } label: {
            HStack(spacing: 12) { content }.foregroundStyle(on ? Ink.text1 : Ink.text2).padding(.horizontal, 12).frame(height: height)
                .background(on ? Ink.fill3 : .clear, in: .rect(cornerRadius: 10)).contentShape(.rect)
        }
        .buttonStyle(.quiet).accessibilityAddTraits(on ? .isSelected : [])
    }
}

/// Что создать — одно и то же в медиатеке и сбоку.
struct LibraryAdd: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        Button(t("pages.library.newPlaylist"), systemImage: "music.note.list") { app.router.sheet = .newPlaylist }
        Button(t("folder.new"), systemImage: "folder.badge.plus") { app.router.sheet = .newFolder }
        Button(t("pages.library.byDescription"), systemImage: "sparkles") { app.router.go(.describe("")) }
    }
}
struct LibrarySort: View {
    @Environment(AppModel.self) private var app
    var body: some View {
        Picker(t("plSort.heading"), selection: Binding { app.library.sort } set: { app.library.setSort($0) }) {
            ForEach([PlaylistSort.recent, .title, .custom], id: \.self) { Text(t("plSort.\($0.rawValue)")).tag($0) }
        }
    }
}
