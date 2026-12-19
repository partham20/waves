#pragma once

#include <QAbstractListModel>
#include <QList>
#include <QUrl>

namespace Waves {

// Albums in the library, optionally only those by one artist.
class AlbumModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(QString artist READ artist WRITE setArtist NOTIFY artistChanged)
    Q_PROPERTY(bool recentFirst READ recentFirst WRITE setRecentFirst NOTIFY artistChanged)
    Q_PROPERTY(int limit READ limit WRITE setLimit NOTIFY artistChanged)
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(QString search READ search WRITE setSearch NOTIFY searchChanged)

public:
    enum Roles { AlbumRole = Qt::UserRole + 1, AlbumArtistRole, YearRole, CoverUrlRole, TrackCountRole };

    struct Album
    {
        QString name;
        QString artist;
        int year = 0;
        QUrl coverUrl;
        int trackCount = 0;
    };

    explicit AlbumModel(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    QString artist() const { return m_artist; }
    void setArtist(const QString &v);
    bool recentFirst() const { return m_recentFirst; }
    void setRecentFirst(bool v);
    int limit() const { return m_limit; }
    void setLimit(int v);
    int count() const { return int(m_albums.size()); }

    QString search() const { return m_search; }
    void setSearch(const QString &search);

public slots:
    void reload();

signals:
    void artistChanged();
    void countChanged();
    void searchChanged();

private:
    QString m_search;
    void scheduleReload();

    QList<Album> m_albums;
    QString m_artist;
    bool m_recentFirst = false;
    int m_limit = 0;
    bool m_reloadPending = false;
};

} // namespace Waves
