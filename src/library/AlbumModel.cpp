#include "library/AlbumModel.h"

#include <QSqlQuery>
#include <QTimer>
#include <QVariant>

#include "library/Library.h"

namespace Waves {

AlbumModel::AlbumModel(QObject *parent)
    : QAbstractListModel(parent)
{
    if (Library *lib = Library::instance())
        connect(lib, &Library::contentChanged, this, &AlbumModel::reload);
    scheduleReload();
}

int AlbumModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_albums.size());
}

QVariant AlbumModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_albums.size())
        return {};
    const Album &a = m_albums.at(index.row());
    switch (role) {
    case Qt::DisplayRole:
    case AlbumRole: return a.name;
    case AlbumArtistRole: return a.artist;
    case YearRole: return a.year;
    case CoverUrlRole: return a.coverUrl;
    case TrackCountRole: return a.trackCount;
    }
    return {};
}

QHash<int, QByteArray> AlbumModel::roleNames() const
{
    return {{AlbumRole, "album"}, {AlbumArtistRole, "albumArtist"}, {YearRole, "year"},
            {CoverUrlRole, "coverUrl"}, {TrackCountRole, "trackCount"}};
}

void AlbumModel::setArtist(const QString &v)
{
    if (m_artist == v)
        return;
    m_artist = v;
    emit artistChanged();
    scheduleReload();
}

void AlbumModel::setRecentFirst(bool v)
{
    if (m_recentFirst == v)
        return;
    m_recentFirst = v;
    emit artistChanged();
    scheduleReload();
}

void AlbumModel::setLimit(int v)
{
    if (m_limit == v)
        return;
    m_limit = v;
    emit artistChanged();
    scheduleReload();
}

void AlbumModel::scheduleReload()
{
    if (m_reloadPending)
        return;
    m_reloadPending = true;
    QTimer::singleShot(0, this, [this] {
        m_reloadPending = false;
        reload();
    });
}

void AlbumModel::setSearch(const QString &search)
{
    if (m_search == search)
        return;
    m_search = search;
    emit searchChanged();
    QTimer::singleShot(0, this, &AlbumModel::reload);
}

void AlbumModel::reload()
{
    Library *lib = Library::instance();
    if (!lib)
        return;

    QString sql = QStringLiteral(
        "SELECT album, (CASE WHEN album_artist <> '' THEN album_artist ELSE artist END) AS aa,"
        " MAX(year), MAX(cover), COUNT(*), MAX(added_at) AS added"
        " FROM tracks WHERE album <> ''");
    QVariantList binds;
    if (!m_artist.isEmpty()) {
        sql += QStringLiteral(" AND (album_artist = ? COLLATE NOCASE OR artist = ? COLLATE NOCASE)");
        binds << m_artist << m_artist;
    }
    if (!m_search.trimmed().isEmpty()) {
        sql += QStringLiteral(" AND (album LIKE ? OR album_artist LIKE ? OR artist LIKE ?)");
        const QString like = QLatin1Char('%') + m_search.trimmed() + QLatin1Char('%');
        binds << like << like << like;
    }
    sql += QStringLiteral(" GROUP BY album COLLATE NOCASE, aa COLLATE NOCASE");
    sql += m_recentFirst ? QStringLiteral(" ORDER BY added DESC") : QStringLiteral(" ORDER BY album COLLATE NOCASE");
    if (m_limit > 0)
        sql += QStringLiteral(" LIMIT %1").arg(m_limit);

    QList<Album> albums;
    QSqlQuery q(lib->database());
    q.setForwardOnly(true);
    q.prepare(sql);
    for (const QVariant &b : std::as_const(binds))
        q.addBindValue(b);
    if (q.exec()) {
        while (q.next()) {
            const QString cover = q.value(3).toString();
            albums.append({q.value(0).toString(), q.value(1).toString(), q.value(2).toInt(),
                           cover.isEmpty() ? QUrl() : QUrl::fromLocalFile(cover), q.value(4).toInt()});
        }
    }

    beginResetModel();
    m_albums = std::move(albums);
    endResetModel();
    emit countChanged();
}

} // namespace Waves
