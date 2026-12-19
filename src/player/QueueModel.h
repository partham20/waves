#pragma once

#include <QAbstractListModel>
#include <QList>

#include "library/Track.h"

namespace Waves {

// The play queue as shown in the Queue panel.
class QueueModel : public QAbstractListModel
{
    Q_OBJECT
    Q_PROPERTY(int count READ count NOTIFY countChanged)
    Q_PROPERTY(int currentIndex READ currentIndex NOTIFY currentIndexChanged)

public:
    enum Roles { TitleRole = Qt::UserRole + 1, ArtistRole, AlbumRole, DurationTextRole, CoverUrlRole, IsCurrentRole };

    explicit QueueModel(QObject *parent = nullptr);

    int rowCount(const QModelIndex &parent = {}) const override;
    QVariant data(const QModelIndex &index, int role) const override;
    QHash<int, QByteArray> roleNames() const override;

    int count() const { return int(m_tracks.size()); }
    int currentIndex() const { return m_current; }
    const QList<Track> &tracks() const { return m_tracks; }
    const Track *at(int i) const { return (i >= 0 && i < m_tracks.size()) ? &m_tracks.at(i) : nullptr; }

    void setTracks(QList<Track> tracks, int current);
    void setCurrentIndex(int i);
    void append(const QList<Track> &tracks);
    void insertNext(const Track &track);
    void removeAt(int i);
    void move(int from, int to);

signals:
    void countChanged();
    void currentIndexChanged();

private:
    QList<Track> m_tracks;
    int m_current = -1;
};

} // namespace Waves
