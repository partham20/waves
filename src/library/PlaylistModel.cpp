#include "library/PlaylistModel.h"

#include <QLocale>
#include <QSqlQuery>
#include <QTimer>
#include <QVariant>

#include "library/Library.h"
#include "library/Track.h"
#include "player/Thumbnailer.h"

namespace Waves {

PlaylistModel::PlaylistModel(QObject *parent)
    : QAbstractListModel(parent)
{
    if (Library *lib = Library::instance()) {
        connect(lib, &Library::playlistsChanged, this, &PlaylistModel::reload);
        connect(lib, &Library::contentChanged, this, &PlaylistModel::reload);
    }
    QTimer::singleShot(0, this, &PlaylistModel::reload);
}

int PlaylistModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_playlists.size());
}

QVariant PlaylistModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_playlists.size())
        return {};
    const Playlist &p = m_playlists.at(index.row());
    switch (role) {
    case IdRole: return p.id;
    case Qt::DisplayRole:
    case NameRole: return p.name;
    case TrackCountRole: return p.trackCount;
    case CoverUrlRole: return p.coverUrl;
    }
    return {};
}

QHash<int, QByteArray> PlaylistModel::roleNames() const
{
    return {{IdRole, "playlistId"}, {NameRole, "name"}, {TrackCountRole, "trackCount"}, {CoverUrlRole, "coverUrl"}};
}

void PlaylistModel::reload()
{
    Library *lib = Library::instance();
    if (!lib)
        return;
    QList<Playlist> playlists;
    QSqlQuery q(lib->database());
    q.setForwardOnly(true);
    if (q.exec(QStringLiteral(
            "SELECT p.id, p.name, (SELECT COUNT(*) FROM playlist_items i WHERE i.playlist_id = p.id),"
            " (SELECT t.cover FROM playlist_items i JOIN tracks t ON t.path = i.path"
            "   WHERE i.playlist_id = p.id AND t.cover <> '' ORDER BY i.position LIMIT 1)"
            " FROM playlists p ORDER BY p.updated_at DESC, p.id DESC"))) {
        while (q.next()) {
            const QString cover = q.value(3).toString();
            playlists.append({q.value(0).toInt(), q.value(1).toString(), q.value(2).toInt(),
                              cover.isEmpty() ? QUrl() : QUrl::fromLocalFile(cover)});
        }
    }
    beginResetModel();
    m_playlists = std::move(playlists);
    endResetModel();
    emit countChanged();
}

VideoModel::VideoModel(QObject *parent)
    : QAbstractListModel(parent)
{
    if (Library *lib = Library::instance())
        connect(lib, &Library::contentChanged, this, &VideoModel::reload);
    if (Thumbnailer *t = Thumbnailer::instance()) {
        connect(t, &Thumbnailer::thumbnailReady, this, [this](const QString &path) {
            for (int i = 0; i < m_videos.size(); ++i) {
                if (m_videos.at(i).path == path)
                    emit dataChanged(index(i), index(i), {ThumbnailRole});
            }
        });
    }
    QTimer::singleShot(0, this, &VideoModel::reload);
}

int VideoModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_videos.size());
}

QVariant VideoModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_videos.size())
        return {};
    const Video &v = m_videos.at(index.row());
    switch (role) {
    case PathRole: return v.path;
    case Qt::DisplayRole:
    case TitleRole: return v.title;
    case FolderRole: return v.folder;
    case DurationTextRole: return v.durationMs > 0 ? formatDuration(v.durationMs) : QString();
    case SizeTextRole: return QLocale().formattedDataSize(v.sizeBytes);
    case ThumbnailRole: {
        Thumbnailer *t = Thumbnailer::instance();
        return t ? t->thumbnailUrl(v.path, v.durationMs) : QUrl();
    }
    }
    return {};
}

QHash<int, QByteArray> VideoModel::roleNames() const
{
    return {{PathRole, "path"}, {TitleRole, "title"}, {FolderRole, "folder"},
            {DurationTextRole, "durationText"}, {SizeTextRole, "sizeText"}, {ThumbnailRole, "thumbnailUrl"}};
}

void VideoModel::setSearch(const QString &search)
{
    if (m_search == search)
        return;
    m_search = search;
    emit searchChanged();
    QTimer::singleShot(0, this, &VideoModel::reload);
}

QUrl VideoModel::urlAt(int row) const
{
    return row >= 0 && row < m_videos.size() ? QUrl::fromLocalFile(m_videos.at(row).path) : QUrl();
}

void VideoModel::reload()
{
    Library *lib = Library::instance();
    if (!lib)
        return;
    QList<Video> videos;
    QSqlQuery q(lib->database());
    q.setForwardOnly(true);
    q.prepare(QStringLiteral("SELECT path, title, folder, duration_ms, size_bytes FROM videos"
                             " WHERE title LIKE ? OR folder LIKE ? ORDER BY added_at DESC, title COLLATE NOCASE"));
    const QString like = QLatin1Char('%') + m_search.trimmed() + QLatin1Char('%');
    q.addBindValue(like);
    q.addBindValue(like);
    if (q.exec()) {
        while (q.next())
            videos.append({q.value(0).toString(), q.value(1).toString(), q.value(2).toString(),
                           q.value(3).toLongLong(), q.value(4).toLongLong()});
    }
    beginResetModel();
    m_videos = std::move(videos);
    endResetModel();
    emit countChanged();
}

} // namespace Waves
