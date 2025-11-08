import { useNavigate } from 'react-router-dom';
import DocumentUpload from '../components/DocumentUpload';

export default function UploadPage() {
  const navigate = useNavigate();

  const handleUploadSuccess = (documentId: string) => {
    navigate(`/document/${documentId}`);
  };

  return <DocumentUpload onUploadSuccess={handleUploadSuccess} />;
}
