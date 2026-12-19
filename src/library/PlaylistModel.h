#pragma once

#include <QAbstractListModel>
#include <QList>
#include <QUrl>

namespace Waves {

// The user's playlists, most recently changed first.
class PlaylistModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY countChanged)

public:
    enum Roles { IdRole = Qt::UserRole + 1, NameRole, TrackCountRole, CoverUrlRole };

    struct Playlist
    {
        int id = -1;
        QString name;
        int trackCount = 0;
        QUrl coverUrl;
    };

    explicit PlaylistModel(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;
    int count() const { return int(m_playlists.size()); }

public slots:
    void reload();

signals:
    void countChanged();

private:
    QList<Playlist> m_playlists;
};

// Video files found in the music folders.
class VideoModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(QString search READ search WRITE setSearch NOTIFY searchChanged)

public:
    enum Roles { PathRole = Qt::UserRole + 1, TitleRole, FolderRole, DurationTextRole, SizeTextRole, ThumbnailRole };

    struct Video
    {
        QString path;
        QString title;
        QString folder;
        qint64 durationMs = 0;
        qint64 sizeBytes = 0;
    };

    explicit VideoModel(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;
    int count() const { return int(m_videos.size()); }
    QString search() const { return m_search; }
    void setSearch(const QString &search);

    Q_INVOKABLE QUrl urlAt(int row) const;

public slots:
    void reload();

signals:
    void countChanged();
    void searchChanged();

private:
    QList<Video> m_videos;
    QString m_search;
};

} // namespace Waves
