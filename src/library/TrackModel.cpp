#include "library/TrackModel.h"

#include <QSqlQuery>
#include <QTimer>

#include "library/Library.h"
#include "library/LibraryDb.h"

namespace Waves {

TrackModel::TrackModel(QObject *parent)
    : QAbstractListModel(parent)
{
    if (Library *lib = Library::instance()) {
        connect(lib, &Library::contentChanged, this, &TrackModel::reload);
        connect(lib, &Library::playlistContentChanged, this, [this](int id) {
            if (id == m_playlistId)
                reload();
        });
    }
    scheduleReload();
}

int TrackModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_tracks.size());
}

QVariant TrackModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_tracks.size())
        return {};
    const Track &t = m_tracks.at(index.row());
    switch (role) {
    case IdRole: return t.id;
    case PathRole: return t.path;
    case Qt::DisplayRole:
    case TitleRole: return t.displayTitle();
    case ArtistRole: return t.displayArtist();
    case AlbumRole: return t.album;
    case AlbumArtistRole: return t.albumArtist;
    case TrackNumberRole: return t.trackNumber;
    case DiscNumberRole: return t.discNumber;
    case YearRole: return t.year;
    case DurationRole: return t.durationMs;
    case DurationTextRole: return formatDuration(t.durationMs);
    case CoverUrlRole: return t.coverUrl();
    case PlaylistPositionRole: return index.row() < m_positions.size() ? m_positions.at(index.row()) : -1;
    }
    return {};
}

QHash<int, QByteArray> TrackModel::roleNames() const
{
    return {
        {IdRole, "trackId"},
        {PathRole, "path"},
        {TitleRole, "title"},
        {ArtistRole, "artist"},
        {AlbumRole, "album"},
        {AlbumArtistRole, "albumArtist"},
        {TrackNumberRole, "trackNumber"},
        {DiscNumberRole, "discNumber"},
        {YearRole, "year"},
        {DurationRole, "duration"},
        {DurationTextRole, "durationText"},
        {CoverUrlRole, "coverUrl"},
        {PlaylistPositionRole, "playlistPosition"},
    };
}

#define WAVES_SETTER(name, member)          \
    void TrackModel::name(const QString &v) \
    {                                       \
        if (member == v)                    \
            return;                         \
        member = v;                         \
        emit filterChanged();               \
        scheduleReload();                   \
    }
WAVES_SETTER(setArtist, m_artist)
WAVES_SETTER(setAlbum, m_album)
WAVES_SETTER(setAlbumArtist, m_albumArtist)
WAVES_SETTER(setSearch, m_search)
#undef WAVES_SETTER

void TrackModel::setPlaylistId(int id)
{
    if (m_playlistId == id)
        return;
    m_playlistId = id;
    emit filterChanged();
    scheduleReload();
}

void TrackModel::setLimit(int limit)
{
    if (m_limit == limit)
        return;
    m_limit = limit;
    emit filterChanged();
    scheduleReload();
}

void TrackModel::setSort(SortOrder v)
{
    if (m_sort == v)
        return;
    m_sort = v;
    emit filterChanged();
    scheduleReload();
}

qint64 TrackModel::totalDurationMs() const
{
    qint64 total = 0;
    for (const Track &t : m_tracks)
        total += t.durationMs;
    return total;
}

QUrl TrackModel::coverUrl() const
{
    for (const Track &t : m_tracks) {
        if (!t.coverPath.isEmpty())
            return t.coverUrl();
    }
    return {};
}

void TrackModel::scheduleReload()
{
    // Coalesce several property changes made in one go from QML.
    if (m_reloadPending)
        return;
    m_reloadPending = true;
    QTimer::singleShot(0, this, [this] {
        m_reloadPending = false;
        reload();
    });
}

void TrackModel::reload()
{
    Library *lib = Library::instance();
    if (!lib)
        return;

    QString sql = QStringLiteral("SELECT * FROM tracks WHERE 1=1");
    QVariantList binds;
    if (m_playlistId >= 0) {
        sql = QStringLiteral("SELECT t.*, pi.position AS playlist_position FROM playlist_items pi"
                             " JOIN tracks t ON t.path = pi.path WHERE pi.playlist_id = ?");
        binds << m_playlistId;
    }
    if (!m_artist.isEmpty()) {
        sql += QStringLiteral(" AND (album_artist = ? COLLATE NOCASE OR artist = ? COLLATE NOCASE"
                              " OR artist LIKE ? ESCAPE '\\')");
        QString escaped = m_artist;
        escaped.replace(QLatin1Char('\\'), QStringLiteral("\\\\")).replace(QLatin1Char('%'), QStringLiteral("\\%"))
            .replace(QLatin1Char('_'), QStringLiteral("\\_"));
        binds << m_artist << m_artist << (escaped + QStringLiteral(",%"));
    }
    if (!m_album.isEmpty()) {
        sql += QStringLiteral(" AND album = ? COLLATE NOCASE");
        binds << m_album;
        if (!m_albumArtist.isEmpty()) {
            sql += QStringLiteral(" AND (CASE WHEN album_artist <> '' THEN album_artist ELSE artist END) = ? COLLATE NOCASE");
            binds << m_albumArtist;
        }
    }
    if (!m_search.trimmed().isEmpty()) {
        const QStringList words = m_search.simplified().split(QLatin1Char(' '));
        for (const QString &w : words) {
            sql += QStringLiteral(" AND (title LIKE ? OR artist LIKE ? OR album LIKE ?)");
            const QString like = QLatin1Char('%') + w + QLatin1Char('%');
            binds << like << like << like;
        }
    }

    if (m_playlistId >= 0) {
        sql += QStringLiteral(" ORDER BY pi.position");
    } else if (!m_album.isEmpty()) {
        sql += QStringLiteral(" ORDER BY disc_no, track_no, title COLLATE NOCASE");
    } else {
        switch (m_sort) {
        case ByTitle: sql += QStringLiteral(" ORDER BY title COLLATE NOCASE"); break;
        case ByArtist: sql += QStringLiteral(" ORDER BY artist COLLATE NOCASE, album COLLATE NOCASE, disc_no, track_no"); break;
        case ByAlbum: sql += QStringLiteral(" ORDER BY album COLLATE NOCASE, disc_no, track_no"); break;
        case ByRecentlyAdded: sql += QStringLiteral(" ORDER BY added_at DESC, id DESC"); break;
        }
    }

    if (m_limit > 0)
        sql += QStringLiteral(" LIMIT %1").arg(m_limit);

    QList<Track> tracks;
    QList<int> positions;
    QSqlQuery q(lib->database());
    q.setForwardOnly(true);
    q.prepare(sql);
    for (const QVariant &b : std::as_const(binds))
        q.addBindValue(b);
    if (q.exec()) {
        while (q.next()) {
            tracks.append(trackFromQuery(q));
            if (m_playlistId >= 0)
                positions.append(q.value(QStringLiteral("playlist_position")).toInt());
        }
    }

    beginResetModel();
    m_tracks = std::move(tracks);
    m_positions = std::move(positions);
    endResetModel();
    emit countChanged();
}

} // namespace Waves
