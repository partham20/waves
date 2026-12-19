#pragma once

#include <QAbstractListModel>
#include <QList>

#include "library/Track.h"

namespace Waves {

// A list of tracks from the library, optionally filtered by artist, album
// or a search string. Used by the Songs view, album and artist pages.
class TrackModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(QString artist READ artist WRITE setArtist NOTIFY filterChanged)
    Q_PROPERTY(QString album READ album WRITE setAlbum NOTIFY filterChanged)
    Q_PROPERTY(QString albumArtist READ albumArtist WRITE setAlbumArtist NOTIFY filterChanged)
    Q_PROPERTY(QString search READ search WRITE setSearch NOTIFY filterChanged)
    Q_PROPERTY(SortOrder sort READ sort WRITE setSort NOTIFY filterChanged)
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(qint64 totalDurationMs READ totalDurationMs NOTIFY countChanged)
    Q_PROPERTY(QUrl coverUrl READ coverUrl NOTIFY countChanged)

public:
    enum SortOrder { ByTitle, ByArtist, ByAlbum, ByRecentlyAdded };
    Q_ENUM(SortOrder)

    enum Roles {
        IdRole = Qt::UserRole + 1,
        PathRole,
        TitleRole,
        ArtistRole,
        AlbumRole,
        AlbumArtistRole,
        TrackNumberRole,
        DiscNumberRole,
        YearRole,
        DurationRole,
        DurationTextRole,
        CoverUrlRole,
    };

    explicit TrackModel(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    QString artist() const { return m_artist; }
    void setArtist(const QString &v);
    QString album() const { return m_album; }
    void setAlbum(const QString &v);
    QString albumArtist() const { return m_albumArtist; }
    void setAlbumArtist(const QString &v);
    QString search() const { return m_search; }
    void setSearch(const QString &v);
    SortOrder sort() const { return m_sort; }
    void setSort(SortOrder v);

    int count() const { return int(m_tracks.size()); }
    qint64 totalDurationMs() const;
    QUrl coverUrl() const; // first song's cover, for album pages

    const QList<Track> &tracks() const { return m_tracks; }

public slots:
    void reload();

signals:
    void filterChanged();
    void countChanged();

private:
    void scheduleReload();

    QList<Track> m_tracks;
    QString m_artist;
    QString m_album;
    QString m_albumArtist;
    QString m_search;
    SortOrder m_sort = ByArtist;
    bool m_reloadPending = false;
};

} // namespace Waves
