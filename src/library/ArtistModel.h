#pragma once

#include <QAbstractListModel>
#include <QList>
#include <QUrl>

namespace Waves {

// Artists in the library, grouped by album artist when the tags have one.
class ArtistModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(QString search READ search WRITE setSearch NOTIFY searchChanged)

public:
    enum Roles { NameRole = Qt::UserRole + 1, TrackCountRole, AlbumCountRole, CoverUrlRole };

    struct Artist
    {
        QString name;
        int trackCount = 0;
        int albumCount = 0;
        QUrl coverUrl;
    };

    explicit ArtistModel(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;
    int count() const { return int(m_artists.size()); }

    QString search() const { return m_search; }
    void setSearch(const QString &search);

public slots:
    void reload();

signals:
    void countChanged();
    void searchChanged();

private:
    QString m_search;
    QList<Artist> m_artists;
};

} // namespace Waves
