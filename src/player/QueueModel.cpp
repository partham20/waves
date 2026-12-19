#include "player/QueueModel.h"

namespace Waves {

QueueModel::QueueModel(QObject *parent)
    : QAbstractListModel(parent)
{
}

int QueueModel::rowCount(const QModelIndex &parent) const
{
    return parent.isValid() ? 0 : int(m_tracks.size());
}

QVariant QueueModel::data(const QModelIndex &index, int role) const
{
    if (!index.isValid() || index.row() >= m_tracks.size())
        return {};
    const Track &t = m_tracks.at(index.row());
    switch (role) {
    case Qt::DisplayRole:
    case TitleRole: return t.displayTitle();
    case ArtistRole: return t.displayArtist();
    case AlbumRole: return t.album;
    case DurationTextRole: return formatDuration(t.durationMs);
    case CoverUrlRole: return t.coverUrl();
    case IsCurrentRole: return index.row() == m_current;
    }
    return {};
}

QHash<int, QByteArray> QueueModel::roleNames() const
{
    return {{TitleRole, "title"}, {ArtistRole, "artist"}, {AlbumRole, "album"},
            {DurationTextRole, "durationText"}, {CoverUrlRole, "coverUrl"}, {IsCurrentRole, "isCurrent"}};
}

void QueueModel::setTracks(QList<Track> tracks, int current)
{
    beginResetModel();
    m_tracks = std::move(tracks);
    m_current = current;
    endResetModel();
    emit countChanged();
    emit currentIndexChanged();
}

void QueueModel::setCurrentIndex(int i)
{
    if (m_current == i)
        return;
    const int old = m_current;
    m_current = i;
    if (old >= 0 && old < m_tracks.size())
        emit dataChanged(index(old), index(old), {IsCurrentRole});
    if (i >= 0 && i < m_tracks.size())
        emit dataChanged(index(i), index(i), {IsCurrentRole});
    emit currentIndexChanged();
}

void QueueModel::append(const QList<Track> &tracks)
{
    if (tracks.isEmpty())
        return;
    beginInsertRows({}, int(m_tracks.size()), int(m_tracks.size() + tracks.size() - 1));
    m_tracks.append(tracks);
    endInsertRows();
    emit countChanged();
}

void QueueModel::insertNext(const Track &track)
{
    const int row = m_current + 1;
    beginInsertRows({}, row, row);
    m_tracks.insert(row, track);
    endInsertRows();
    emit countChanged();
}

void QueueModel::removeAt(int i)
{
    if (i < 0 || i >= m_tracks.size())
        return;
    beginRemoveRows({}, i, i);
    m_tracks.removeAt(i);
    endRemoveRows();
    if (i < m_current)
        --m_current;
    else if (i == m_current)
        m_current = -1;
    emit countChanged();
    emit currentIndexChanged();
}

void QueueModel::move(int from, int to)
{
    if (from == to || from < 0 || to < 0 || from >= m_tracks.size() || to >= m_tracks.size())
        return;
    beginMoveRows({}, from, from, {}, to > from ? to + 1 : to);
    m_tracks.move(from, to);
    endMoveRows();
    if (m_current == from)
        m_current = to;
    else if (from < m_current && to >= m_current)
        --m_current;
    else if (from > m_current && to <= m_current)
        ++m_current;
    emit currentIndexChanged();
}

} // namespace Waves
