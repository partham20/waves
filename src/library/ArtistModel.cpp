#include "library/ArtistModel.h"

#include <QSqlQuery>
#include <QTimer>
#include <QVariant>

#include "library/Library.h"

namespace Waves {

ArtistModel::ArtistModel(QObject *parent)
    : QAbstractListModel(parent)
{
    if (Library *lib = Library::instance())
        connect(lib, &Library::contentChanged, this, &ArtistModel::reload);
    QTimer::singleShot(0, this, &ArtistModel::reload);
}

int ArtistModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_artists.size());
}

QVariant ArtistModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_artists.size())
        return {};
    const Artist &a = m_artists.at(index.row());
    switch (role) {
    case Qt::DisplayRole:
    case NameRole: return a.name;
    case TrackCountRole: return a.trackCount;
    case AlbumCountRole: return a.albumCount;
    case CoverUrlRole: return a.coverUrl;
    }
    return {};
}

QHash<int, QByteArray> ArtistModel::roleNames() const
{
    return {{NameRole, "name"}, {TrackCountRole, "trackCount"}, {AlbumCountRole, "albumCount"}, {CoverUrlRole, "coverUrl"}};
}

void ArtistModel::setSearch(const QString &search)
{
    if (m_search == search)
        return;
    m_search = search;
    emit searchChanged();
    QTimer::singleShot(0, this, &ArtistModel::reload);
}

void ArtistModel::reload()
{
    Library *lib = Library::instance();
    if (!lib)
        return;

    QList<Artist> artists;
    QSqlQuery q(lib->database());
    q.setForwardOnly(true);
    q.prepare(QStringLiteral(
        "SELECT (CASE WHEN album_artist <> '' THEN album_artist ELSE artist END) AS name,"
        " COUNT(*), COUNT(DISTINCT album), MAX(cover)"
        " FROM tracks GROUP BY name COLLATE NOCASE HAVING name <> '' AND name LIKE ?"
        " ORDER BY name COLLATE NOCASE"));
    q.addBindValue(QLatin1Char('%') + m_search.trimmed() + QLatin1Char('%'));
    if (q.exec()) {
        while (q.next()) {
            const QString cover = q.value(3).toString();
            artists.append({q.value(0).toString(), q.value(1).toInt(), q.value(2).toInt(),
                            cover.isEmpty() ? QUrl() : QUrl::fromLocalFile(cover)});
        }
    }

    beginResetModel();
    m_artists = std::move(artists);
    endResetModel();
    emit countChanged();
}

} // namespace Waves
